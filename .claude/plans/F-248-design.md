# F-248, Image and region histograms in the showcase

**Status**: approved
**Epic ref**: E38.43
**Sprint**: S48
**Estimate**: 3w

This is design round 3, written on the shared design worktree
`work/s48-design`, `git rev-parse --short=8 HEAD` = `0f6e4558` (run this
session), which is also the head of `sprint/s48`. It replaces the round 2
plan in place. The round 1 independent review found 8 defects, 8 smells and
5 nitpicks. The round 2 independent confirmation found 5 defects, 8 smells
and 4 nitpicks, and confirmed every ruling has a section, every recomputed
number (AC1, AC2, AC3, AC4, AC14, AC17), the F-279 colour refusal computed
in `histogram_json` through `colour::recipe` with code
`histogram-colour` independent of `region_extent`, the tiers, the D8
writer list, AC19's command and tolerances, and the prose. The round 2
rulings are recorded under `## Lead amendment after design round 2` with
the change each forces. Every changed fact was re-executed in this session
with the command named where the claim carries weight. Facts about
`page.html` are from this tree and the implementer re-reads every cited
line at landing, because F-202 and the stories ordered ahead of this one
will have moved them.

The two cornerstone3D 5.8.2 reads were taken read-only from the pinned dist
under `tools/oracle/node_modules/@cornerstonejs/` in the operator's main
checkout at `/Users/atulsharma/Documents/projects/tensorbee/ocelli` (that
dist is not present in this worktree, `ls tools/oracle` this session), this
session.

## Lead amendment after design round 1

Each ruling below is the lead's. The section names what changed. Body
references to these rulings are written `round 1 D4` and to the round 2
section `round 2 D4`, because the two rounds reuse the letters.

- **D1, remote hooks.** F-202's plan, as amended in its round 5, has
  `remoteRelease` redraw the local frame with
  `showIndex(vp, vp.viewIndex)` from the cache
  (`.claude/plans/F-202-design.md` near line 2640, read this session), so
  the release re-ask rides the draw commit this story hooks. The
  activation function `showRemoteFrame(vp)` is named at
  `F-202-design.md:1328` and never runs a local draw, so a stale local
  histogram would sit over a remote frame. The story builds after F-202
  integrates. It hooks `showRemoteFrame(vp)` to clear the canvases,
  caption and note and refuse by name, and relies on the release's
  `showIndex` redraw for the re-ask. Both are named as edits to F-202's
  landed functions in the write set. AC9 now reads: local graph drawn,
  remote displayed, canvases cleared and sentence shown before any
  further input, then release re-draws.
- **D2, more triggers.** The active-cell change
  (`setActive`, `page.html:7564` to `:7590`, the write `activeCell = cell`
  at `:7576`), the layout reset (`resetViewports`, `activeCell = 0` at
  `page.html:4551`) and series selection (`loadSeries`, `page.html:2854`)
  join the triggers. New AC13: two-cell layout, activate the other cell,
  the graph is that cell's image.
- **D3, the too-large literal.** The page maps the code `too-large` to its
  own literal sentence naming the 4096 by 4096 walk limit
  (`REGION_SAMPLE_CAP`, `measure.rs:35`), as `askMeasure` maps it to
  `TOO_LARGE` (`page.html:5918`, the constant at `:1011`). The browser AC
  asserts that literal. The route's own sentence for `TooLarge` is
  "the frame is larger than this preview will draw" (`preview.rs:370`),
  and it is never shown for a frame the preview draws. The preview's own
  cap is `MAX_PIXELS` `8192 * 8192` (`preview.rs:138`), so a 4097 by 4096
  frame is drawn by the preview and refused by the walk, which is why the
  distinction is load-bearing. New AC18.
- **D4, literal refusals.** The literal refusal sentences for the image and
  region forms are written in Scope. The all-padding refusal is decided
  inside `histogram_json` on `samples.is_empty()`, so every other walk
  refusal keeps its own code. A region outside the image and a zero-radius
  ellipse stay `Degenerate`. The composition's return type is defined. AC3's
  400 is asserted through `serve_on` in `tests/measure.rs`.
- **D5, the caption.** The round 1 caption example's bin was wrong. The
  correct arithmetic is `(804 + 12) / 256 = 3.1875`. The caption format is
  specified: min and max reach the caption byte for byte as the reply's own
  text, the width by one stated rule, and `histogram.mjs` asserts the exact
  caption literal for AC1.
- **D6, the window band stays.** The band is drawn on its own layer over
  the bars, so the bars are asserted unchanged through a data attribute.
  Edges per VOI function with citations, the value-to-x mapping and the
  clipping rule are in Scope, and AC17 hand-computes each function.
- **D7, the no-slowdown floor.** The ask goes out only after the frame's
  preview has committed, a held hit with no second decode, and after
  scrubbing settles, with the settle rule stated and the existing debounce
  shape reused. The held-hit guarantee's mechanism is restated by round 2
  D1 and round 2 D2. `viewer.scroll_rate` and `viewer.resident_memory` run
  before and after on the F-216 host as AC19, judged against the recorded
  bands and never a new tolerance. The round 1 sentence "no before and
  after run is owed" is removed.
- **D8, concurrent writers enumerated.** The list is in Dependencies, with
  the command that produced it, and the rule that the coordinator orders
  the writers and F-248 rebases onto whatever has landed.
- **S1**, the whole story starts after F-202 and F-245 are both done.
- **S2**, the shared route machinery is named: `viewer.preview_source`,
  `decode_for_value`, `busy_reply` (503) and the page's handling of it,
  `retire_request_body(charge, ...)` in the dispatch arm, and the image
  form with a non-empty body refused as `region_route` refuses.
  `X-Ocelli-Region` is dropped: the region form is a shape token plus a
  points body, the `/measure` form.
- **S3**, single choke points hooked: `togglePanel` (covering the button at
  `page.html:1695` and the `]` key at `:6887`), one selection setter or
  `paintMarks`, and `remeasure`.
- **S4**, every no-re-ask claim is tested: invert, rotate, flip, zoom, pan,
  W/L drag and preset. AC5 lists all seven.
- **S5**, a two-frame enhanced fixture with different per-frame intercepts
  (PS3.3 C.7.6.16) and a MONOCHROME1 fixture whose counts equal the
  MONOCHROME2 case. AC14 and AC15.
- **S6**, AC2 rejects a viewer-side binning copy and a bin count other
  than 256, and one mark's `/histogram` count, min, max and
  `padding_excluded` equal `/measure`'s stats. AC2 and the new AC16.
- **S7**, the caption names the image position the page already shows, not
  the in-file frame index.
- **S8, amended by round 2 D4.** The round 1 text said remote refusals
  ride `#remote-state` as F-202 rules. Round 2's D4 reverses it on the
  lead's ruling: the refusal goes to this panel's own `#histogram-note`,
  because F-202 owns that line's seven sentences
  (`.claude/plans/F-202-design.md:1401` to `:1410`, and `:2556` names the
  set as the seven sentences of Scope item 5) and F-248 writing there
  would race or overwrite them. `#remote-state` at `page.html:766` has
  one writer today, `remoteState` at `:1577`, and stays F-202's.
- **N1**, `PreviewError::code` is the `impl` block at `preview.rs:329` to
  `:350` (read this session, the round 1 citation `:306` to `:322` was
  wrong).
- **N2**, `use.html:851` is the `ocelli-geom` function list and stays. The
  panel description goes in README's viewer prose.
- **N3**, the `docs/lld/cache.md` flight sentence at lines 302 to 304 omits
  `/region` today. F-248's edit adds `/region` and `/histogram` together.
- **N4**, the full-image rectangle is the index rectangle `(0, 0)` to
  `(w - 1, h - 1)`, stated in Scope.
- **N5**, the canvas backing is sized by `devicePixelRatio`. Scope says how.
- **F-279.** F-279 (E38.69, S48, `docs/sprints/BACKLOG.md:402`) lands
  before F-248 and, per the lead's amendment, removes the colour region
  refusal at `page.html:4957` and `region_extent`'s check at
  `measure.rs:424` to `:426`, implementing the luminance region window on
  colour frames. Nothing here rests on or copies that refusal. The
  histogram keeps refusing a colour frame with its own reason and its own
  code inside `histogram_json`, independent of `region_extent`. F-279 is
  in Dependencies and the concurrent-writer lists.

## Lead amendment after design round 2

Each ruling below is the lead's. The section named says what changed, and
every fact a ruling asserts was re-executed in this session. References
to these rulings carry the `round 2` prefix in the body.

- **D1, the flight claim is struck.** The round 2 text said a histogram
  ask that lands during a first decode "joins that same flight, so no
  ask can spawn a second decode". That is not the mechanism. `Flight` is
  a per-file counter, `take_off` increments `in_flight[id]` and `land`
  decrements it (`held.rs:1847` to `:1866`, `awk` this session), so two
  concurrent `Shared` lookups each run a decode, and `docs/lld/cache.md`
  295 to 308 describes exactly that. The real guarantee is different and
  tighter: the ask is a held hit because it is sent only after
  `/preview` stored the current frame and the page drew it, which D2
  makes explicit. An eviction re-decode is the same legitimate decode
  `/measure` does. Struck at the transcription paragraph and the ask
  flow.
- **D2, the ask is gated on the drawn frame.** A drawn marker is
  recorded in `applyGrey` beside `commitLabels`, `vp.drawnKey =
  noteKey(image)` under the existing `image === currentImage(vp)` guard
  (`page.html:3199` to `:3201`), and the tile equivalent is recorded in
  `paintTiles` when the current image's own tile has painted
  (`paintGrey` at `:3957` inside the loop from `:3919`).
  `scheduleHistogram` sends only when `vp.drawnKey ===
  noteKey(currentImage(vp))`, otherwise it defers to the draw hook. The
  frame-change hook moves to that commit point. New AC20: hold
  `/preview` for frame N, no `/histogram` is sent until it commits, the
  caption names N, the source is `held`.
- **D3, the token is invalidated around remote display.**
  `showRemoteFrame(vp)` and any trigger that finds
  `activeViewport().remoteDisplayed` bump the panel generation, cancel
  the settle timer and run the clear-and-refuse step, not a bare return.
  The commit step re-checks the generation and `remoteDisplayed`.
  `remoteRelease` bumps the generation so its post-release ask is not
  deduplicated against the pre-remote token. AC9 adds a reply in flight
  when the remote frame appears and a two-cell switch onto the remote
  cell. Reconciled with F-202's round 5 amendment: `remoteRelease`
  redraws with `showIndex` (`F-202-design.md` near `:2640`), which
  supersedes the round 1 premise text that cited `:1385`. That premise
  is corrected in the round 1 record above.
- **D4, LEAD RULING, reversing round 1 S8.** The remote refusal goes to
  `#histogram-note`, not `#remote-state`, because F-202 owns that
  line's seven sentences (`F-202-design.md:1401` to `:1410`, `:2556`)
  and F-248 writing there would race or overwrite them. S8's record and
  AC9 are amended above and below.
- **D5, the constant-span band mapping is defined.** When the reply's
  max equals its min, an edge below min maps to 0, an edge above min
  maps to 256, and an edge equal to min maps to 0. AC17 gains a case on
  the 7, 7 frame of AC2.
- **S1, no extra validator call.** The round 2 text had the region form
  call `ocelli_geom::ellipse` on the region's radii before the walk.
  Dropped. The walk's own `region_contains` calls `radii()`
  (`crates/ocelli-geom/src/region.rs:180` to `:186`, `grep -n` and
  `sed -n` this session), which refuses a zero radius as `Degenerate`
  (`:185` to `:186`), so a degenerate ellipse is refused by the path the
  histogram already takes, once, in the library.
- **S2, the form is an enum.** `histogram_json` takes a
  `HistogramForm` (`Image`, or `Region(MeasureShape, &[ImagePoint])`)
  instead of an `Option<&RegionShape>`, so the reply's `shape` field and
  the padding sentence can be chosen. The route picks the padding
  sentence, because the route parsed the form and the refusal type stays
  form-free.
- **S3, the real per-frame precedence path.** The two-frame fixture's
  per-frame rescale is read by `rescale` (`preview.rs:2263`) through
  `resolved_decimals` (`:2143`) into
  `MultiframeMetadata::resolve`
  (`crates/ocelli-dicom/src/multiframe.rs:234`, whose doc comment states
  the PS3.3 C.7.6.16 per-frame precedence), not through `corner_token`
  (`preview.rs:2718`), which reads the echo fields for the corner
  readout. The transcription section is corrected.
- **S4, the colour refusal's reason, restated.** The reason is that a
  colour frame has no modality-value domain: D-23 and D-29 record that a
  three-sample frame never enters stages 1 to 3 because PS3.3 C.11's
  chain does not apply to it, and the luminance or per-channel choice is
  a separate decision. The round 1 reason "a colour frame has no window"
  is false after D-29, which windows colour frames per channel, and
  after F-279, which windows a colour region by luminance. The page
  decides the client-side sentence from `image.info.colour` and sends
  nothing for a frame `drawable()` rejects.
- **S5, the region-form too-large literal names both limits.** The walk
  has two caps, `REGION_SAMPLE_CAP` (`measure.rs:35`) and
  `FREEFORM_WORK_CAP` (`:38`), both refused `TooLarge` in
  `checked_region` (`measure.rs:636` to `:641`, `sed -n` this session).
  The region literal names both. The image literal names the walk cap
  only, which is the only one its form can hit.
- **S6, a failed ask is retryable.** A 503 or a network failure clears
  the last-issued token, so the next trigger re-asks instead of being
  deduplicated against a request that never committed.
- **S7, the explicit write set.** Listed in Dependencies: `measure.rs`,
  `serve.rs`, `lib.rs` (the re-exports, `lib.rs:37`, so tests import
  from the crate root as `tests/measure.rs:19` does today), `page.html`,
  `tests/measure.rs`, `tests/browser/histogram.mjs`, `bin/ocelli.sh`,
  `more.html`, `README.md`, `docs/lld/cache.md`.
- **Open question, LEAD RULING.** Remote histograms are deferred,
  option (a). The refusal sentence stays, More names the gap, and the
  follow-up backlog row is proposed in this plan for the coordinator to
  file at F-202's integration. The question is closed under Open
  questions.
- **N1**, the dispatch arm lines are `/value` at `serve.rs:547`,
  `/measure` at `:552`, `/region` at `:567`, the `match` ends at `:605`
  and `retire_request_body` is `:612` (`grep -n` and `sed -n` this
  session). The round 2 citations were off by one.
- **N2**, AC17's width-401 case uses centre 100, so the edges are
  `-100.5` and `299.5` and clip to `0.00` and `256.00`.
- **N3**, the caption template is
  `{unit}, min {min}, max {max}, bin {width}, {count} values`, one
  string with the padding clause appended when the tally is not zero.
- **N4**, `vp.shownWindow.width` is `grey.widthText`
  (`page.html:3192`, `awk` this session), the text of the
  `X-Ocelli-Window-Width` header (`:3697`), so the band converts the
  width with `Number()` at the draw. The round 2 review named
  `page.html:3194`, which is this tree's `auto: grey.auto`, the line
  after. The verified line is `:3192` on this tree.

## Lead amendment after design round 3

The coordinator applies the recovered round-4 review rulings: current-pair
and drawn-image commit checks, a discriminating zero-span edge, the held
preview timer/toggle sequence, read-time body cap, active-cell re-arming
on remote release, fault-path clear and complete public re-exports.
The tile marker records noteKey(image) only for index0 when image is the
current image at paint time. New suite registration also updates the
viewer-browser gate --list description.

## Normative source, transcribed

### `docs/hld/05-rendering.md`, section 7

```text
Anything wanting compute — GPU segmentation, histogram passes,
compute-based resampling — is tier A only and must degrade, not fail.
```

The GPU histogram pass is tier A compute. This story is not that pass. The
allocation note for F-248 in `docs/sprints/allocation.json` (read this
session with `python3` over the parsed row) says: "Existing CPU arithmetic
is sufficient for this UI. F-128 retains later GPU compute." F-128 is the
S57 story "Per-frame histogram and ROI statistics on GPU"
(`docs/sprints/BACKLOG.md:474`, read this session). This story builds the
viewer UI on the CPU provider and touches no kernel.

### `docs/hld/26-differentiating-capabilities.md`, section 31

```text
Every tier-A kernel declares a fallback — CPU, or a worker — so a feature
degrades rather than fails on WebGL2. A kernel with no fallback marks its
feature unavailable; it never silently produces a different answer.
```

(section 31's fallback rule, `docs/hld/26-differentiating-capabilities.md:74`,
read this session.) The kernel list is at `:82`. Section 31's rule is
applied twice here, once for the tier answer and once for the remote frame:
a feature that cannot run answers with a named unavailable, it never
quietly produces a different result.

### `docs/hld/15-lut-chain.md`, sections 18, 18.2 and the stage rule

```text
This is the highest-risk arithmetic in the project. It is specified in DICOM
PS3.3 C.11 and the stages apply strictly in order. Implement it once, in
ocelli-pixel, and let the shader read the parameters — do not let a second
copy of this logic appear anywhere.
```

(section 18's preamble, `docs/hld/15-lut-chain.md:20`, read this session.)

```text
| 1. Modality LUT | Stored to Modality | Rescale slope/intercept, or a
Modality LUT Sequence which takes precedence |
```

(the stage table, `docs/hld/15-lut-chain.md:25` to `:29`, read this
session. 18.1's `modality` signature is `Modality(sv.0 * slope +
intercept)` at `:33` to `:35`.)

Section 18.2's three functions, transcribed from the HLD
(`docs/hld/15-lut-chain.md:43` to `:56`, read this session), which is the
tree's own quotation of PS3.3:

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

The same three formulas are written in the shader that reads them,
`crates/ocelli-render/shaders/voi.wgsl`, whose header says they are
"transcribed from section 18.2 character for character" (read this
session). No copy of PS3.3 was opened in this session and none is in the
tree. The band edges in this plan are derived from the transcription above
and the shader, and the per-function PS3.3 citations are the lead's ruling
(LINEAR `C.11.2.1.2.1`, LINEAR_EXACT `C.11.2.1.3.2`, SIGMOID
`C.11.2.1.3.1`) plus the HLD's own comment citations. That is stated
plainly rather than presented as a standard read.

A histogram over an image is a statistic over modality values. F-211's
approved plan states the rule this story inherits: "Region statistics are
in modality units, so they are taken after stage 1 and before stage 2. The
window never enters them." Stage 1 for the viewer's statistic is the held
frame's own `ValueFacts.modality` (`examples/folder-viewer/src/value.rs:84`
to `:86`, "Stage 1, a copy of the held frame's recipe. A Modality LUT
Sequence never reaches it.", read this session), and the unit is
`ValueFacts::unit()` (`value.rs:108`, "The unit token, such as `HU`").
PS3.3 C.11.1 is the citation for the value itself, `m * SV + b`.

### `crates/ocelli-geom/src/stats.rs`, the histogram provider

The provider this story calls, transcribed from the doc comment and the
signature (read this session, the doc comment at `stats.rs:231` to
`:244` and the signature at `:245`):

```rust
pub fn histogram(samples: &[f64], counts: &mut [u32]) -> Result<Histogram, GeomError>
```

```text
A value on an interior edge belongs to the higher bin. The edge is the
minimum plus the width times the bin. Negative zero is that same value.
Edges count only up to the first one that does not rise above the edge
before it. A sample above that edge, other than the maximum, is in the
bin of the edge before it. The maximum belongs to the last bin, including
when that edge does not advance. Equal samples all land in bin 0.
```

`Histogram` holds `min`, `max` and `width` (`stats.rs:32` to `:41`), and
`counts` lives in the caller's buffer. The module doc states the commit
rule at `stats.rs:9`, "A histogram writes the caller's bins only after the
samples validate", and F-075's approved plan states it again under
Ownership, commit and recovery: "The commit point is the return of `Ok`.
A refusal writes nothing." `roi_statistics` is at `stats.rs:126`. The
library rules are held by `crates/ocelli-geom/tests/stats.rs`, whose named
cases include `an_interior_edge_belongs_to_the_higher_bin` (`:114`),
`the_maximum_of_a_narrow_range_is_the_last_bin` (`:124`) and
`equal_samples_fill_the_first_bin` (`:142`) (read this session).

### `examples/folder-viewer/src/measure.rs`, the walk this story reuses

Read this session.

- `region_samples` at `measure.rs:591` walks the clipped bounds once and
  keeps each contained non-padding sample. Its doc comment cites PS3.3
  C.7.5.1.1.2 for the padding rule ("a padding sample is compared in stored
  space and is not a modality value, so it is excluded and counted") and
  PS3.3 C.11.1 for the value rule ("each kept sample is
  `ModalityTransform::apply` of the stored value, the held frame's stage 1,
  widened from `f32` to `f64` without loss"). Both the region statistics
  and the region window read their samples here, which is the shared
  sample set this story joins.
- `checked_region` at `measure.rs:627` refuses a bounding box above
  `REGION_SAMPLE_CAP` (`measure.rs:35`, `4096 * 4096`, "One request keeps
  at most 128 MiB of monochrome or 384 MiB of three-channel colour `f64`
  samples"), a freeform above `FREEFORM_WORK_CAP` (`measure.rs:38`,
  `1 << 28`) and a self-crossing ring (`measure.rs:644` to `:646`).
- `region_of` at `measure.rs:543` builds the `RegionShape` from a
  `MeasureShape` and the page's points. The region histogram reuses it, so
  the histogram and the statistics share one shape rule.
- The pixel-centre rule is F-211's: a sample at column `c`, row `r` has its
  centre at the index point `(c, r)` and belongs to the region when that
  centre is inside the shape or on its boundary. The page sends its stored
  points unchanged and the server applies the half-pixel shift once, in
  `ImagePoint::to_index` (`value.rs:63` to `:66`, the shift constant
  `PAGE_PIXEL_CENTRE` at `value.rs:49`).
- The zero-radius ellipse is refused `Degenerate` by the library's own
  path: `region_contains` for an ellipse calls `radii()`
  (`crates/ocelli-geom/src/region.rs:78`, the function at `:180` to
  `:186`), which refuses a zero radius as `GeomError::Degenerate`
  (`:185` to `:186`. The same rule stated for the area function,
  "A zero radius is degenerate rather than area 0", is
  `crates/ocelli-geom/src/measure.rs:468`, read this session). The
  histogram's walk calls `region_contains` per sample
  (`measure.rs:604`), so the region form needs no extra validator call
  and a degenerate ellipse is refused by the same library rule the
  measurement uses.
- The per-frame functional-group precedence the two-frame fixture needs
  is the rescale path the histogram reads: `rescale`
  (`examples/folder-viewer/src/preview.rs:2263`) asks `resolved_decimals`
  (`:2264` to `:2265`, the function defined at `:2143`), which calls
  `MultiframeMetadata::resolve`
  (`crates/ocelli-dicom/src/multiframe.rs:234`) with
  `TopLevelFallback::Allowed`. `resolve`'s doc comment states the rule,
  "DICOM PS3.3 C.7.6.16 gives per-frame values precedence over shared
  values", and its body returns a present per-frame element before the
  shared one (read this session). A two-frame enhanced builder exists at
  `examples/folder-viewer/tests/preview.rs:1569` (`enhanced_frames`) and
  is the model for AC14's fixture. `corner_token`
  (`preview.rs:2718`, whose doc comment the round 2 plan cited) is the
  echo-field path for the corner readout and reads no rescale, so it is
  not the fixture's path.

### `examples/folder-viewer/src/preview.rs`, the error codes

`PreviewError::code` is the `impl` block at `preview.rs:329` to `:350`
(read this session, correcting round 1). The codes are `not-part10`,
`attribute`, `colour-unavailable`, `colour-not-applicable`, `too-large`,
`decode`, `window`, `frame`, `point`, `calibration`,
`self-intersecting`, `degenerate`, `modality` and `region`. `TooLarge`'s
sentence is "the frame is larger than this preview will draw"
(`preview.rs:370`). `error_reply` answers a 400 whose `X-Ocelli-Error` is
`code()` and whose body is the `Display` sentence
(`serve.rs:2514` to `:2517`, read this session).

### `examples/folder-viewer/src/serve.rs`, the route conventions

Read this session.

- The POST dispatch is the `match` at `serve.rs:539` to `:605`, with
  `/value` at `:547`, `/measure` at `:552` and `/region` at `:567`. Each
  arm ends with `retire_request_body(charge, request.body)` (for example
  `:552` to `:555`), which frees the pooled body on the thread that
  allocated it (`retire_request_body` at `:612`). The new arm does the same.
- `measure_route` at `serve.rs:1820` is the pattern: it validates headers,
  parses the points body with `parse_measure_points` (`:1872` to `:1890`,
  "ASCII `x,y` pairs separated by one space, each number a finite decimal,
  at most `FREEFORM_POINT_CAP` pairs"), then reads through
  `viewer.preview_source(id, frame)` (`held.rs:1350`, "Frame or shared
  posted bytes. The file stays in the cache."). `PreviewSource::Gone`
  answers `gone()` (410, `serve.rs:2519`). `Hit` reads the held frame.
  `Shared` calls `decode_for_value` (`serve.rs:2034`, "Decode one frame of
  a held file for `/value` and `/measure`, and store it. The decode is the
  one `/preview` runs on a frame miss"), whose `Ok(None)` means no decode
  slot was free and answers `busy_reply()` (`serve.rs:1149`, a 503 with
  "this process is already serving its connection limit"). The decode
  flight is a per-file counter, not a join: `take_off` increments
  `in_flight[id]` and `land` decrements it (`held.rs:1847` to `:1866`,
  read this session), so two concurrent `Shared` lookups each run a
  decode, which `docs/lld/cache.md` 295 to 308 states. The route never
  relies on a shared decode, because the page sends a histogram ask only
  after `/preview` stored the current frame and the page drew it, so the
  normal ask reads the held frame, and an eviction re-decode is the same
  legitimate decode `/measure` does.
- The page's handling of the 503 is the `!response.ok` path: the body
  text becomes the shown error, as `askMeasure` does today
  (`page.html:5915` to `:5921`, read this session). No special 503 branch
  exists and none is added.
- `region_route` at `serve.rs:2208` refuses a non-empty body with 400,
  code `header`, "a file id and a body cannot be sent together"
  (`:2212` to `:2217`). The image histogram form refuses the same way.
- `Request` carries `shape` at `serve.rs:71` and `region` at `:73`. The
  histogram route reads `shape` and never `region`, so no new tracked
  header is needed and `X-Ocelli-Region` is dropped from this story.
- The reply marks its decode provenance: `reply.source` becomes the
  `X-Ocelli-Source` header (`serve.rs:2682` to `:2683`), `held` or
  `decoded` (for example `measure_route` at `:1849`). The
  browser suite reads it for the no-second-decode assertion.

### `examples/folder-viewer/src/page.html`, the flows this story extends

Read this session. Line numbers are from this tree and move when F-202 and
the stories ahead land, so the implementer re-reads them.

- The tools panel `#inspector` opens at `:886`. WINDOW is `:887` to
  `:899`, MARKS starts at `:900`, MOUSE at `:924`, KEYS at `:942`. The
  new section is inserted between WINDOW and MARKS.
- The measurement vocabulary is `MEASURE_SHAPE` at `:1002` to `:1010`,
  mapping the page's mark kinds `rect`, `ellipse` and `contour` onto the
  tokens `rectangle`, `ellipse` and `freeform`.
- The frame-change commit point is the grey draw. `drawGrey` at `:3865`
  is the one function both grey draw paths call, `:3198` from
  `applyGrey` and `:5084` from the live window drag, and tile mode
  draws through `paintTiles` at `:3919`, whose loop paints each tile
  with `paintGrey` at `:3957`. `applyGrey` (`:3188`) writes
  `vp.shownWindow` at `:3190` to `:3195`, `width: grey.widthText` at
  `:3192`, then calls `drawGrey` at `:3198`, then under the guard
  `image === currentImage(vp)` at `:3199` calls `commitLabels` at
  `:3200`, which is where the drawn marker is recorded. `commitLabels`
  at `:3031` writes the counter at `:3040` to `:3042`,
  `(viewIndex + 1) / count`, with " of total" appended when the series
  omits images, and it is called right after `drawGrey` in `applyGrey`
  (`:3200`), on the fault path (`:3095`) and from `syncControls`
  (`:7610`). `showIndex` is `:3047`. `currentImage` is `:2951` to
  `:2955`, `noteKey` is `:2980`, `drawable` is `:2947` to `:2948`,
  `activeViewport` at `:7377`.
- The current window in modality units is `dragWindow(vp)` at `:7364` to
  `:7375`: draft, then shown, then override, then the file's own
  `windowCenter`, `windowWidth` and `windowFunction` through
  `currentWindowText` (`:7353`) and `knownFunction` (`:7359`). The info
  fields are served by `/inspect` (`preview.rs:3588` to `:3603`, read
  this session). This is the band's source.
- The marks repaint is `paintMarks` at `:6352`, guarded by a signature
  check at `:6354` to `:6356` that returns early when nothing changed.
  Mark select, deselect, delete and edit-commit all end in it
  (`:5191`, `:5326`, `:5849`, `:6339`), and drag moves do not call it
  per event (the pointer-up paths at `:5306` and `:5318` call it once
  after `pointsMoved`). The measured-mark ask is `remeasure` at `:5861`
  and the note key check is at `:5843` to `:5846`.
- The panel toggles: `togglePanel` at `:2159`, called by the button at
  `:1695` and the `]` key at `:6887`. The preference restore at `:1883`
  writes the body class directly, `document.body.classList.toggle(...)`,
  and does not go through `togglePanel`, and the initial load adds the
  class at `:1697` before first paint. `syncPanels` reads the class at
  `:2429`.
- The region window's request pattern, a POST with a 410 re-post through
  `ensureFile`, is `postRegion` at `:4923` to `:4932` and `fetchRegion`
  at `:4934` to `:4949`, and `applyRegion`'s latest-wins token is the
  `still` closure at `:4966`.
- The DICOMweb status line is `#remote-state` at `:766`, inside
  `section#remote` at `:764`. `remoteRelease` is `:1551` today and F-202
  extends it. `showRemoteFrame(vp)` is F-202's activation function and
  does not exist on this tree (`grep -n showRemoteFrame page.html`
  returns nothing, run this session).
- The active-cell change is `setActive` at `:7564` to `:7590`, with the
  write `activeCell = cell` at `:7576`. The layout reset is
  `resetViewports` at `:4519` with `activeCell = 0` at `:4551`. Series
  selection is `loadSeries` at `:2854`, wired to the series rows at
  `:2732` to `:2733`.
- The scrubber input handler at `:1889` to `:1892` calls `showIndex`
  directly with no debounce. The page's one existing trailing-token
  debounce is the checks pattern, `checksShown` and `checksDue` at
  `:7140` to `:7152` with `CHECKS_DELAY_MS = 300` at `:1127`. The canvas
  backing convention is `const ratio = window.devicePixelRatio || 1`
  (for example `:4139`, `:4593`).

### `examples/folder-viewer/tests/`, the harnesses this story joins

Read this session. `tests/measure.rs` builds synthetic Part 10 files with
the `Spec` builder (`:26` to `:52`), asserts compositions through
`measured`, `expect`, `expect_refusal` and `contains` (`:190` to `:233`),
and drives real HTTP through `serve_on` with the `start`, `post_file`,
`measure_request`, `ask` and `refused_with` helpers (`:900` to `:958`).
Its import list is `:17` to `:20`. The 4097 by 4096 frame that
`/measure` refuses is built and asserted at `:816` to `:828`. The React
demo's own line is `examples/viewer-react/src/manipulation-panel.tsx:30`
(`<p>Histogram unavailable</p>`) with its test at
`manipulation-panel.test.tsx:17`, both read this session, and both stay.

### cornerstone3D 5.8.2, the reference

Re-run this session against the pinned dist.

1. **The pinned 5.8.2 packages contain no histogram of any kind.**
   `grep -rli histogram` over
   `tools/oracle/node_modules/@cornerstonejs/` exits 1 with no files
   (run this session). There is no image histogram, no ROI histogram and
   no histogram utility in `core`, `tools`, `dicom-image-loader` or
   `utils`. The More matrix row's Cornerstone column, "Statistics APIs.
   Histogram UI is application work" (`more.html:161`), is accurate. This
   story adds a capability the reference does not have, and the More row
   says so rather than claiming parity.
2. **The reference's ROI statistics are `BasicStatsCalculator`.**
   `tools/dist/esm/utilities/math/basic/BasicStatsCalculator.js:93`
   computes `stdDev = Math.sqrt(squaredDiffSum / state.count)`, the
   population form, and `RectangleROITool.js` caches `mean`, `stdDev`,
   `max`, `min` from `statsCalculator.getStatistics()` (read this
   session). The statistics this viewer shows agree with the reference's
   definitions, and the histogram rides beside them in the same units.
   The graph's correctness is proved by hand-computed fixtures over the
   transcribed rules, not by an oracle comparison, because the oracle
   compares rendered pixels and a counts panel is not a rendered pixel.

### PS3.3 sections the fixtures cite

No copy of PS3.3 was opened in this session and none is in the tree. The
section list below is the one the tree's own doc comments and approved
plans carry, and the fixtures inherit those wordings rather than a fresh
transcription. The three VOI function citations in D6 come from the HLD's
transcription and the lead's ruling, as stated above.

- PS3.3 C.11.1, the modality value, `m * SV + b`, recorded in
  `value.rs:3` to `:5` and in `region_samples`' doc comment at
  `measure.rs:584` to `:590`.
- PS3.3 C.7.5.1.1.2, Pixel Padding Value, compared in stored space and
  excluded from the samples, recorded in the same walk's doc comment.
- PS3.3 C.7.6.16, the per-frame functional groups of an enhanced
  multiframe, named for AC14's fixture.
- PS3.3 C.7.6.2 and C.7.6.2.1.1, the spacing and the plane equation,
  which the histogram does not read, so a region without usable spacing
  still has a histogram, exactly as `region_extent`'s doc comment states
  at `measure.rs:412`.

## What the specification does not cover

The HLD names the histogram twice, as a tier A compute kernel and in the
degradation rule. It names no UI, no route, no bin count, no units rule
for a graph and no behaviour for colour, padding, remote or enhanced
frames. Every decision below is made by this plan and attributed here.

1. **The bin count.** 256 bins, fixed, the More page's own library
   example (`more.html:457`, `let mut counts = [0_u32; 256]`, read this
   session). The reply carries `bins: 256`, the page refuses a reply
   whose `counts.length` is not `bins`, and the page performs no binning
   of its own, so there is no second copy of the bin rule. Decided
   locally.
2. **The route.** `POST /histogram`, beside `/measure` and `/region`, in
   the `/measure` header form: `X-Ocelli-File`, `X-Ocelli-Frame`, and for
   a region `X-Ocelli-Shape` plus the points body. `X-Ocelli-Region` is
   not used. Decided locally.
3. **The panel.** A new HISTOGRAM section in `#inspector` between WINDOW
   and MARKS, with a bars canvas, a band overlay canvas, a caption line
   and a note line. Decided locally. A modal sheet is rejected because
   the histogram is a while-you-work display.
4. **Colour frames refuse, with their own code.** A colour image answers
   a named refusal and no graph is drawn, neither one channel graph nor
   three. The reason is that a colour frame has no modality-value
   domain: D-23 and D-29 record that a three-sample frame never enters
   stages 1 to 3 because PS3.3 C.11's chain does not apply to it, and
   the luminance or per-channel choice is a separate decision
   (round 2 S4). The
   round 1 phrasing "a colour frame has no window" is false after D-29,
   which windows colour frames per channel, and after F-279, which
   windows a colour region by luminance. The check is
   `histogram_json`'s own, through the shared `crate::colour::recipe`
   test, and it maps to its own code, never to `region_extent`'s
   refusal, which F-279 removes. The page decides its client-side
   sentence from `image.info.colour` and sends nothing for a frame
   `drawable()` rejects (round 2 S4). Three RGB channel histograms over display
   values would need a sampling-domain decision that is its own story.
   Decided locally, reason per the round 2 S4.
5. **Remote frames refuse.** While a remote frame is displayed in the
   active viewport the panel sends nothing, the canvases, caption and
   note are cleared, and the sentence is written to this panel's own
   `#histogram-note` (round 2 D4), not to `#remote-state`, which F-202
   owns. The alternative, computing the remote frame's histogram decode
   side, needs `ocelli-geom` in F-202's decode graph, a new export, a
   new message kind, a D-35 allowlist edit and a decode-budget
   re-baseline. The lead ruled round 2 that this is deferred, option
   (a), and the question is closed under Open questions, with the
   follow-up backlog row proposed there.
6. **Region histograms come from selected region marks.** A rectangle,
   ellipse or freeform mark selected in the marks list is the region, and
   only when it still exists and its `noteKey` is the current image's,
   the rule `remeasure` applies at `page.html:5843` to `:5846`. The
   region-window drag is not a mark and gets no histogram. A non-region
   mark selected leaves the image histogram shown. Decided locally.
7. **A refusal replaces the graph.** A refused or superseded ask clears
   the canvases and writes the sentence. The last valid graph is never
   presented as current. Decided locally.
8. **The padding tally is one caption field.** `padding_excluded` appears
   in the reply, in the caption text when it is not zero, and nowhere
   else. Decided locally.
9. **The all-padding refusal is the route's own, decided on
   `samples.is_empty()`.** An all-padding frame or region answers a 400
   with code `histogram` and a form-specific sentence. Every other walk
   refusal keeps its own code through `error_reply`: a region outside
   the image and a zero-radius ellipse stay `Degenerate`. An over-cap
   walk answers the existing `too-large` code. Decided per the round 1
   D4.
10. **The image histogram walks the whole frame through the region walk.**
    The full-image rectangle is the index rectangle `(0, 0)` to
    `(w - 1, h - 1)` (round 1 N4), built directly in index space with no
    half-pixel shift, so the padding rule, the caps and the colour
    refusal are the walk's own and exist once. The consequence is a
    declared limit: a frame whose pixel count is above `4096 * 4096`,
    such as `4097 * 4096`, answers `too-large`, exactly as `/measure`
    refuses the same frame's regions today
    (`tests/measure.rs:816` to `:828`). The limit is stated in the docs
    and mapped to a page literal (round 1 D3), never hidden.
11. **The window band is a drawing, not a statistic.** The band is drawn
    on its own overlay canvas over the bars (round 1 D6), from
    `dragWindow(activeViewport())` in modality units. It never changes
    the counts and never enters a statistic. The bars canvas carries
    `data-histogram-counts`, the committed counts joined with commas, so
    a test asserts the bars' data unchanged while the band moves.
    Decided locally, per the lead's ruling. The band converts its centre
    and width with `Number()` at the draw, because `vp.shownWindow.width`
    is `grey.widthText`, the header text (`page.html:3192`,
    round 2 N4). When the
    reply's max equals its min, an edge below min maps to 0, an edge
    above min maps to 256 and an edge equal to min maps to 0
    (round 2 D5).
12. **No GPU path, no kernel, no new dependency.** F-128 owns the GPU
    histogram. The write set has no `Cargo.toml` and no file under
    `crates/`.
13. **The React demo is unchanged.** The demo's "Histogram unavailable"
    line (`manipulation-panel.tsx:30`, verified this session) is the
    demo's own manipulation report and stays, and its test
    (`manipulation-panel.test.tsx:17`) keeps passing.
14. **The reply carries the caption's numeric text.** Following the
    `push_stats` precedent (`measure.rs:776`, where the server builds
    the `text` the page shows, with the Display note at `:785` to
    `:786`), the histogram reply carries a
    `text` field built server-side, so min and max reach the caption as
    the reply's f32 text and the width as the reply's f64 text, and the
    page applies no reformatting of its own (round 1 D5). Decided locally.
15. **The settle rule.** No scrub debounce exists on this tree (the
    scrubber input handler calls `showIndex` directly, `page.html:1889`
    to `:1892`, read this session). The ask is scheduled by a trailing
    300 ms token timer in the shape of the page's one existing debounce,
    the checks pattern (`:7140` to `:7152`, `CHECKS_DELAY_MS = 300` at
    `:1127`), under a new `HISTOGRAM_SETTLE_MS` constant defined beside
    it. Every trigger resets the timer. Decided locally, per round 1 D7.
16. **The refusal sentences are literal.** The exact strings are in
    Scope. Decided per round 1 D3 and round 1 D4.
17. **The ask is gated on the drawn frame.** The page sends a histogram
    ask only after the current frame's grey has committed to the active
    viewport, recorded as `vp.drawnKey` beside `commitLabels` in
    `applyGrey` and by the tile equivalent in `paintTiles`. This is why
    the normal ask is a held hit, and it is why the route needs no
    decode-flight guarantee (round 2 D1 and round 2 D2). Decided per the lead's
    ruling.
18. **A failed ask is retryable.** A 503 or a network failure clears the
    last-issued token, so the next trigger re-asks (round 2 S6). A
    refusal is final for its token, a transport failure is not.
    Decided per the lead's ruling.

## Problem and reproducer

Source tree `0f6e4558`. Start the viewer with `npm run dev`, open the
synthetic study, and look for a histogram. There is none. The More page
states it: the matrix row at `more.html:161` reads
`<span class="viewer-state none">Not yet</span>No histogram view`, the
nav mark at `:232` carries `not yet`, and the section at `:449` to `:464`
says "Not yet in the viewer. Histogram calculation is built." and "No
viewport or shell control draws a histogram." The calculation it names
exists and nothing in the viewer calls it:
`grep -rn histogram examples/folder-viewer/src/*.rs examples/folder-viewer/tests/*.rs packages/core/src/*.ts` (run this session) returns
no production caller, so `ocelli_geom::histogram` has no viewer caller. A
viewer that measures a region's mean and SD cannot show how its values
are distributed, which is the question a wrong window answer starts with.

Expected observation after this story: the tools panel has a HISTOGRAM
section that shows the current frame's modality-value distribution with a
unit label, min, max, bin width, count and the padding tally, follows the
scrubber, the active cell, the series selection and the marks selection,
shows a selected region mark's distribution over that mark's samples,
draws the active window as a band over the bars, refuses colour frames,
padding-only frames and over-cap frames by name, and refuses a remote
frame by name once F-202 lands.

## Scope, API and compatibility

The commit gate compares generation, current-pair token and the actual drawn
image marker, immediately before updating every canvas/caption/attribute.
A request-time token check alone is insufficient across a pending preview.
The read-time body cap at serve.rs2953 treats /histogram like /measure,
using MEASURE_BODY_CAP before reading the body. The lib.rs re-export includes
HistogramRefusal, histogram_frame and histogram_region_frame, because the
measure module is private. All three are in the explicit write set.


### In scope

The two compositions in `examples/folder-viewer/src/measure.rs`, next to
`measure_frame` (`:261`) and `region_extent_frame` (`:388`):

```rust
pub fn histogram_frame(bytes: &[u8], frame: u32) -> Result<String, HistogramRefusal>
pub fn histogram_region_frame(
    bytes: &[u8],
    frame: u32,
    shape: MeasureShape,
    points: &[ImagePoint],
) -> Result<String, HistogramRefusal>
```

The shared builder, taking the form as an enum (round 2 S2) so the
reply's `shape` field and the form's sentence are chosen from it:

```rust
pub(crate) enum HistogramForm<'a> {
    Image,
    Region(MeasureShape, &'a [ImagePoint]),
}

pub(crate) fn histogram_json(
    held: &HeldFrame,
    frame: u32,
    form: HistogramForm<'_>,
) -> Result<String, HistogramRefusal>
```

The refusal type, new and public because the compositions are exported:

```rust
pub enum HistogramRefusal {
    /// The walk refused. Its own code and sentence stand.
    Walk(PreviewError),
    /// A colour frame has no modality histogram. Code `histogram-colour`.
    Colour,
    /// Every sample is padding. Code `histogram`, sentence per form.
    Padding,
}
```

`histogram_json` runs in order: the colour check through
`crate::colour::recipe(held)`, mapped to `HistogramRefusal::Colour` and
independent of `region_extent` (round 1 D4 and the F-279 amendment), then
`region_samples`, whose per-sample `region_contains` refuses a
zero-radius ellipse `Degenerate` through `radii()`
(`crates/ocelli-geom/src/region.rs:180` to `:186`, round 2 S1, no extra
validator call), then `if samples.is_empty()` answers `Padding`, then
`ocelli_geom::histogram` into a 256-slot buffer, then serialization. The
image form passes `HistogramForm::Image`, and its walk region is the
index rectangle `(0, 0)` to `(w - 1, h - 1)` (round 1 N4), built directly in
index space with no half-pixel shift. The region form passes
`HistogramForm::Region(shape, points)`, builds the `RegionShape`
through `region_of` (`measure.rs:543`) and applies the half-pixel shift
through `ImagePoint::to_index` exactly as `/measure` does. The reply's
`shape` field comes from the form: `image`, or the region's
`MeasureShape::token()`. `HistogramRefusal::Padding` carries no form:
the route parsed the form, so the route picks the padding sentence
(round 2 S2).

The reply JSON, produced by hand-built strings in the `push_stats` style
(`measure.rs:776`):

```text
{"shape":"image","frame":0,"bins":256,"counts":[...],"min":-980,
 "max":-920,"width":0.234375,"unit":"HU","count":4,"padding_excluded":0,
 "text":"HU, min -980, max -920, bin 0.234375, 4 values"}
```

`counts` has exactly 256 entries. `min` and `max` are narrowed from the
walk's `f64` extremes through `f32_from_f64` for the reason
`region_statistics` states at `measure.rs:770` ("Each extreme is one
sample widened from `f32`, so narrowing is exact"), and serialized with
Rust's `Display`, the shortest text that reads back as the same value,
which never uses an exponent (`measure.rs:785` to `:786`). `width` is the
library's `f64` written the same way. `unit` is `ValueFacts::unit()`.
`count` is the number of binned samples and `padding_excluded` the walk's
tally. `shape` is `image` or the `MeasureShape::token()` of the region.
`text` is the caption's numeric segment, built server-side so the
caption's min, max and width are the reply's own characters, the one
template `{unit}, min {min}, max {max}, bin {width}, {count} values`
(round 2 N3), then `, {padding_excluded} padding excluded` appended when the
tally is not zero.

The route in `examples/folder-viewer/src/serve.rs`: a
`("POST", "/histogram")` arm beside `/measure` at `serve.rs:552`, ending
in `retire_request_body(charge, request.body)` like every sibling arm
(round 1 S2), and a `histogram_route` beside `measure_route` (`:1820`). The forms:

- Missing `X-Ocelli-File` answers 400, code `header`, "a histogram
  request names a file id".
- No `X-Ocelli-Shape` and a non-empty body answers 400, code `header`,
  "a file id and a body cannot be sent together", the wording and code
  `region_route` uses at `serve.rs:2212` to `:2217` (round 1 S2). With an empty
  body it is the image histogram.
- A shape token that is not a region, that is `length`, `angle`, `cobb`
  or `bidirectional`, or that `MeasureShape::from_token` rejects,
  answers 400, code `header`, "a histogram request names a region
  shape", before any decode. A region token requires a points body that
  `parse_measure_points` accepts and that `MeasureShape::accepts`
  allows, else 400, code `points`, "the point list is not usable", the
  `measure_route` wording.
- The read is through `viewer.preview_source(id, frame)`, `gone()` on
  `Gone`, `decode_for_value` on `Shared` with `busy_reply()` on
  `Ok(None)`, and `error_reply` for every `HistogramRefusal::Walk`.
  `Colour` and `Padding` answer 400 with their own codes and the literal
  sentences below. The reply sets `source` exactly as `measure_route`
  does at `serve.rs:1849`, `held` or `decoded`, so the
  `X-Ocelli-Source` header that AC6 asserts exists on this route too.

The literal refusal sentences (round 1 D3 and round 1 D4):

| Where | Code | Sentence |
|-------|------|----------|
| Route, all padding, image form | `histogram` | `every sample of this frame is a padding value, so there is no histogram` |
| Route, all padding, region form | `histogram` | `every sample of this region is a padding value, so there is no histogram` |
| Route, colour frame | `histogram-colour` | `a colour frame has no modality histogram` |
| Route, over-cap walk | `too-large` | the existing `TooLarge` Display, unchanged |
| Page note, too-large, image form | none | `This image is larger than the 4096 by 4096 sample walk limit, so there is no histogram.` |
| Page note, too-large, region form | none | `This region is larger than the 4096 by 4096 sample walk limit, or above the freeform work cap, so there is no histogram.` |
| Page note, colour | none | `Histograms are available on monochrome images. This image is colour.` |
| Page note, remote frame | none | `Histograms are not available on the remote frame.` |

The region-form page literal names both caps, the 4096 by 4096 walk and
`FREEFORM_WORK_CAP` (`measure.rs:38`), because `checked_region` refuses
either one `TooLarge` (`measure.rs:636` to `:641`, round 2 S5). The
image form can only hit the walk cap, so its literal names that one.

The page maps the code `too-large` to its own literal, as `askMeasure`
maps it to `TOO_LARGE` at `page.html:5918` (round 1 D3). Every other route
refusal shows the reply body in the note line, including the 503
sentence. The page refuses a colour source client side and sends no
request, from `image.info.colour` (round 2 S4), the same info record whose
`monochrome` field `applyRegion` checks at `page.html:4957` today,
without copying that refusal's fate, since
F-279 removes the region window's check and not the info field. A frame
`drawable()` rejects commits no grey, so no grey-draw hook fires and no histogram request is
sent for it (round 2 S4).

### The panel, specified

The section carries `<h2>HISTOGRAM</h2>`, a `<canvas id="histogram">`
256 by 64 CSS pixels with `role="img"`, an overlay canvas
`<canvas id="histogram-band">` of the same box, absolutely positioned
over the bars with `pointer-events: none`, `<p id="histogram-caption">`
and `<p id="histogram-note" class="note-text">`. It is inserted between
the WINDOW section ending at `page.html:899` and the MARKS section
starting at `:900`.

Both canvases size their backing store to the CSS box times
`window.devicePixelRatio` and scale their 2D contexts by that ratio, the
page's existing convention (`page.html:4139`), with the CSS size fixed at
256 by 64 (round 1 N5).

The ask flow, one function `scheduleHistogram()`:

- The source of truth is the pair (active viewport's current image,
  selected region mark), and the token is the file id, the frame, the
  shape, the mark's revision and a panel generation. A region mark is
  used only when it is one of `rect`, `ellipse`, `contour`, when it
  still exists, and when its `noteKey` is the current image's, the rule
  `remeasure` applies at `page.html:5843`.
- The drawn gate (round 2 D2): the page records a drawn marker,
  `vp.drawnKey = noteKey(image)`, in `applyGrey` beside `commitLabels`
  under the existing `image === currentImage(vp)` guard
  (`page.html:3199` to `:3201`), and the tile equivalent records it in
  `paintTiles` when the current image's own tile has painted, after the
  `paintGrey` call at `:3957` for `index` 0, that view's
  `series.images[vp.viewIndex]`. `scheduleHistogram` sends only when
  `vp.drawnKey === noteKey(currentImage(vp))`. Otherwise it defers to
  the draw hook and sends nothing, so an ask can only be sent for a
  frame whose grey has committed, which is why the normal ask is a held
  hit. The frame-change hook lives at that commit point, not at the end
  of `drawGrey`, because the marker is recorded in `applyGrey` after its
  `drawGrey` call returns.
- The band repaint is separate and stays on both grey draw paths: the
  end of `drawGrey` (`page.html:3865`, called from `applyGrey` at
  `:3198` and from the live window drag at `:5084`) repaints the band
  from the current `dragWindow()` when a graph is committed, and
  `paintTiles` does the same for the tile path. No ask rides those
  hooks, which is why a live W/L drag moves the band with
  `data-histogram-counts` unchanged (AC5) and sends nothing.
- It sends nothing when the body has the `no-inspector` class and when
  there is no current image. A frame `drawable()` rejects commits no
  grey, so the drawn gate never opens for it and nothing is sent
  (round 2 S4).
- The remote invalidation (round 2 D3). `showRemoteFrame(vp)` and any
  trigger that finds `activeViewport().remoteDisplayed` bump the panel
  generation, cancel the settle timer and run the clear-and-refuse
  step, which clears both canvases, the caption and the note and writes
  the remote sentence to `#histogram-note` (round 2 D4). It is not a bare
  return. The commit step re-checks the generation and
  `vp.remoteDisplayed` before it draws, so a reply in flight when the
  remote frame appears is dropped. `remoteRelease` bumps the generation
  so its post-release ask is not deduplicated against the pre-remote
  token, and its redraw is F-202's `showIndex(vp, vp.viewIndex)`
  (`F-202-design.md` near `:2640`), which fires the draw hook.
- One request is in flight and one is pending, latest wins, the pattern
  `applyRegion` uses with its `still` closure at `page.html:4966`. A
  reply whose token is stale (not equal to the token recomputed from the current image/region pair) is dropped before anything is drawn. Require activeViewport().drawnKey===noteKey(replyImage) as well. On mismatch clear the last-issued token so the next draw hook re-asks. A
  trigger whose token equals the last issued or committed token skips
  the ask entirely, which is what makes the no-re-ask claims of AC5
  hold, while the band still repaints from the current window. A 503 or
  a network failure clears the last-issued token, so the next trigger
  re-asks instead of being deduplicated against a request that never
  committed (round 2 S6).
- A trigger starts or resets the 300 ms trailing token timer
  (`HISTOGRAM_SETTLE_MS`, the checks debounce shape at
  `page.html:7140` to `:7152`), so scrubbing asks once, after it settles
  (round 1 D7). So the normal ask finds the frame held and the reply's
  `X-Ocelli-Source` is `held`. The route's `Shared` decode and its
  503 `busy_reply()` remain the honest behaviour for a caller that asks
  before the frame is drawn, such as a direct API caller, and the page
  never relies on them.
- A 410 re-posts once through `ensureFile`, the `fetchRegion` pattern
  (`page.html:4934` to `:4949`).
- On a committed reply the bars canvas is drawn from `counts`, one
  vertical bar per bin, heights scaled to the largest count, and
  `data-histogram-counts` is set to the counts joined with commas. The
  band overlay is then drawn from the stored counts' min and max and the
  current `dragWindow()`.
- The caption reads `{Shape word}, {position}, {reply text}`. The shape
  word is the reply's `shape` field with its first letter uppercased.
  The position is the `#counter` text read at the commit step, after the
  token has matched, so it is the drawn frame's own position:
  `commitLabels` writes it synchronously beside the draw
  (`page.html:3040` to `:3042`, called right after `drawGrey` at
  `:3200`), and a stale token never reaches the draw. It is never the
  in-file frame index (round 1 S7). The reply text is shown as received, no
  reformatting (round 1 D5). For AC1's fixture the literal is `Image, 1 / 1,
  HU, min -980, max -920, bin 0.234375, 4 values`. The caption is the
  bars canvas's `aria-label`.
- The band's value-to-x mapping is
  `x(v) = (v - min) / (max - min) * 256` CSS pixels over the reply's
  `[min, max]`, and an edge outside that range clips to the canvas
  edge (round 1 D6). When the reply's max equals its min (round 2 D5), an edge below
  min maps to 0, an edge above min maps to 256, and an edge equal to
  min maps to 0. The centre and width come from `dragWindow()` and are
  converted with `Number()` at the draw, because `vp.shownWindow.width`
  is the header text (`page.html:3192`, round 2 N4). The edges per function,
  from the transcribed formulas:
  LINEAR shades from `(c - 0.5) - (w - 1) / 2` to
  `(c - 0.5) + (w - 1) / 2` (PS3.3 C.11.2.1.2.1 as the ruling cites it,
  the HLD's 18.2 comment cites C.11.2.1.2), LINEAR_EXACT from
  `c - w / 2` to `c + w / 2` (PS3.3 C.11.2.1.3.2), and SIGMOID has no
  hard edge, so it draws the centre line at `c` and dashed marks at
  `c - w / 2` and `c + w / 2` and says so (PS3.3 C.11.2.1.3.1). All
  three draw the centre line at `c`. The band canvas carries
  `data-histogram-band`, the function name and the two edges in CSS
  pixels through `toFixed(2)`, so a test asserts the literal.
- On a refusal the canvases are cleared and the note line carries the
  sentence. On a remote display the clear-and-refuse step runs and the
  sentence is written to `#histogram-note` (round 2 D4), the panel's own note
  line, never to `#remote-state` (round 2 D4, F-202's line).
- The re-ask and repaint triggers, hooked once each (round 1 S3 and
  round 2 D2): the
  commit points that record the drawn marker and schedule the ask, in
  `applyGrey` beside `commitLabels` and in `paintTiles` after the
  current image's tile paints, each guarded to the active viewport,
  `paintMarks` after its
  signature check (`:6354`, which covers mark select, deselect, delete
  and edit-commit, and fires only on a real change), `remeasure`
  (`:5861`), `togglePanel` when the inspector becomes visible
  (`:2159`, covering the button at `:1695` and the `]` key at `:6887`),
  the preference restore when it clears the class (`:1883`, which
  writes the class directly and so needs its own one-line call),
  `setActive` (`:7576`), `resetViewports` (`:4551`), `loadSeries`
  (`:2854`), and F-202's `remoteRelease` (round 1 D1 and round 2 D3,
  the generation bump). `showRemoteFrame(vp)` is the clear-and-refuse
  hook (round 1 D1 and round 2 D3).

### Explicit non-goals

- No GPU histogram, no kernel, no `ocelli-compute` change. F-128 owns it.
- No change to `ocelli-geom`, `ocelli-pixel`, `ocelli-dicom`, the wasm
  crates, `packages/` or any manifest. The write set has no `Cargo.toml`.
- No histogram on a remote frame in this story. Named unavailable.
- No RGB channel histograms on colour frames. Named unavailable.
- No histogram for the region-window drag's transient rectangle.
- No bin-count control, no log scale, no cumulative curve, no export.
- No change to `/measure`'s reply, to the measurement list, or to any
  existing suite's expectations.
- No `X-Ocelli-Region` header and no new tracked header.
- No patient data anywhere. The fixtures are synthetic builders and the
  browser suite runs synthetic files it builds itself.

### Compatibility

The route is additive and every existing route, reply and suite is
unchanged. The page gains one inspector section, which no existing suite
asserts on: `grep -c "inspector" examples/folder-viewer/tests/browser/*.mjs`
(run this session) names only `preferences.mjs`, whose lines are about
the hide-state preference, and no suite counts the inspector's sections.
The counts the page draws come only from a reply's `counts` array
produced by `ocelli_geom::histogram`. The page performs no binning
arithmetic of its own, so there is no second copy of the bin rule.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `POST /histogram`, image form | `decode_held`, `region_samples`, `ocelli_geom::histogram` | The index rectangle `(0,0)` to `(w-1,h-1)`, padding excluded, stage 1 applied, 256 bins | The reply JSON or a named 400 |
| `POST /histogram`, region form | The same walk through `region_of` and the page's points | F-211's pixel-centre rule, the caps, the self-crossing and zero-radius refusals | The reply JSON or a named 400 |
| `ocelli_geom::histogram` | `crates/ocelli-geom/src/stats.rs:245`, unchanged | A non-empty sample list and a 256-slot buffer | `Histogram` and the written counts |
| The page's HISTOGRAM section | The route through `fetch` with the token guard | Latest wins, remote and colour refusals, the inspector visibility | Bars, band, caption, note |
| The marks selection | `paintMarks` and `remeasure`, the page's own state | Only region marks, only on their own image | The region histogram for that mark |
| F-202's remote display | `vp.remoteDisplayed`, `showRemoteFrame`, `remoteRelease` | The guard before any fetch, the generation bump and clear-and-refuse step, the hooks in F-202's landed functions | The named refusal on `#histogram-note`, no request |
| Existing `/measure`, `/region`, `/value` | Unchanged | Unchanged | Unchanged replies and suites |

Ownership recorded once here. Units, the histogram's unit is
`ValueFacts::unit()`, the same token the probe readout and the
measurement list use. Rounding, none is new, the counts are integers and
the caption shows the reply's own text. Selection, the frame belongs to
the page and the walk is per request. Conversion, stage 1 is applied
inside the walk exactly as for every statistic, and the window is never
applied. The bin rule exists once, in `ocelli-geom`, and the page owns
only drawing.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Viewer open, panel visible, monochrome frame drawn | Frame becomes current and commits | One settled `POST /histogram`, bars, band and caption drawn for that frame | A refused ask clears the canvases and writes the sentence, no stale graph is shown as current |
| Panel visible, invert, rotate, flip, zoom, pan, W/L drag or preset | Any of them | No request, `data-histogram-counts` unchanged, the band repaints from the new window | Not applicable, the histogram does not depend on the presentation |
| Two-cell layout, other cell activated | `setActive` | The token changes, one settled ask, the graph is that cell's image | The previous cell's graph is never shown as current |
| Layout reset or series selection | `resetViewports`, `loadSeries` | One settled ask for the surviving or new series' current frame | A superseded reply is dropped by the token |
| Region mark selected | Selection event through `paintMarks` | One region ask for that mark's points and frame | A superseded selection's reply is dropped by the token |
| Region mark edited | `remeasure`, revision increments | One new region ask, the old reply's token is stale | A late reply for the old shape is dropped |
| Region mark deleted or deselected | Selection event | One image ask for the current frame | The deleted mark's histogram is never drawn |
| Scrub while a reply is in flight | Newer frame commits | The stale reply is dropped, the trailing ask runs after the settle timer | No graph from another frame is ever shown |
| Ask sent before the frame is drawn, for example a trigger during a held `/preview` | The drawn gate finds `vp.drawnKey` not matching | Nothing is sent, the ask defers to the draw hook | No `Shared` decode is spawned by the panel, the route's 503 stays for direct callers |
| `/preview` for the current frame is held, then commits | The draw hook records the marker and schedules | One ask after the commit, the caption names that frame, the source is `held` (AC20) | No ask is sent for an undrawn frame |
| Reply arrives 503 or the fetch rejects | The commit step | The last-issued token is cleared, the note shows the body or the failure, the next trigger re-asks (round 2 S6) | A failed ask never poisons the token check into permanent silence |
| Colour frame current | Frame becomes current | No request, the note names it, the canvases are cleared | No channel graph, no zero-count graph presented as data |
| Frame `drawable()` rejects | The fault path commits, no grey | No histogram request. Clear both canvases and caption and write This image cannot be drawn, so there is no histogram. beside the faultShown hook | Nothing is presented for the faulted frame, no client-side invention |
| All-padding frame or region | Ask | 400, code `histogram`, the form's literal sentence | The canvases are cleared, the previous graph is not presented as current |
| Remote frame shown, F-202 landed | `showRemoteFrame` | The generation bumps, the settle timer cancels, canvases, caption and note are cleared, the sentence on `#histogram-note`, before any further input | No request, no local graph over the remote frame, a bare return would leave stale counts drawn |
| Reply in flight when the remote frame appears | The remote display | The commit step drops the reply on the generation and `remoteDisplayed` re-check | A late local graph never draws over the remote frame |
| Two-cell switch onto the cell showing the remote frame | `setActive` finds `remoteDisplayed` | The clear-and-refuse step runs, nothing is sent | The other cell's graph is never shown as the remote cell's |
| Remote released | `remoteRelease`, generation bumped, the `showIndex` redraw | One fresh ask and draw of the local frame | The refusal sentence is replaced by the graph, the bump keeps the ask from being deduplicated |
| Panel hidden (`no-inspector`) | Any trigger | No request | On show through `togglePanel` or the restore, one settled ask runs |

Invariants that span consumers. The counts always come from
`ocelli_geom::histogram` over the walk's samples, never from the page.
The histogram is over modality values and is invariant under the window,
the invert flag and the transform. A shown graph's caption names the
position and shape it belongs to, and a caption without a graph is never
drawn. Padding is excluded in stored space and counted, never binned.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| The sample `Vec<f64>` and the counts buffer | The route's request thread, per request | The request, not an address | The reply is fully written to the socket | Both are dropped at the reply's end, the walk's peak is the cap `measure.rs:32` to `:35` declares |
| The reply body | The route | One response | the 200 or 400 returns | A walk refusal answers 400 before any body is built, `error_reply` at `serve.rs:2514` |
| The drawn canvases, caption and data attributes | The page's commit step | The panel generation plus the reply's token | The draw returns, the caption and attributes are set, after the generation and `remoteDisplayed` re-check (round 2 D3) | A stale token or a stale generation drops the reply before the draw, so a refusal after staging never replaces a committed graph |
| The in-flight and pending asks | `scheduleHistogram` | One token per ask | The fetch resolves and the token still matches | An identical repeat ask is never sent, the token comparison at schedule time. A 503 or a network failure clears the last-issued token so the next trigger retries (round 2 S6) |

Validation preceding an idle return. The reply's `counts.length` is
checked against `bins` before the draw, and a mismatched or short reply
is treated as a refusal, not drawn from. A frame whose ask succeeded and
a later ask that refused never leave a mixed state, the canvases,
caption, note and attributes are written together in one commit step.
The sequence valid draw, invalid request, valid retry is AC6's and AC7's
subject, exercised before and after a settled graph. A refused request
never replaces the last usable graph with a mixed state, and the
remote-display clear is one atomic step over both canvases, caption and
note.

## Numbered acceptance inventory

AC21: start with a successfully drawn histogram, scroll to an undrawable
fixture and assert both canvases and caption clear, the fault-path sentence
names no histogram and no request is sent. Scroll back to a drawable frame,
then assert its graph and caption return. The browser histogram suite owns
this row. It rejects leaving the old graph visible or silently returning
from the draw hook while the selected frame changes.


| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | A synthetic 4 by 1 unsigned frame, stored `20, 40, 40, 80`, Rescale Slope `1`, Intercept `-1000`, Rescale Type `HU`, no padding. The image histogram reply is `min -980`, `max -920`, `width 0.234375`, `unit "HU"`, `count 4`, `padding_excluded 0`, and `counts` has 1 at index 0, 2 at index 85 and 1 at index 255, all other entries 0. Hand-computed: the modality values are PS3.3 C.11.1's `SV * 1 + (-1000)`, giving `-980, -960, -960, -920`, the span is 60, `60 / 256 = 0.234375` exactly, `-980` is bin 0, `-960` is `20 / 0.234375 = 85.33` so bin 85, and `-920` is the maximum so the last bin. The caption is the exact literal `Image, 1 / 1, HU, min -980, max -920, bin 0.234375, 4 values` (round 1 D5, round 1 S7) | `tests/measure.rs` fixtures written before the route code and mutation-killed, plus `histogram.mjs` asserting the caption literal and a non-empty bars canvas | Binning the stored values fails the `min`/`max`/`unit` assertions, it would answer `min 20, max 80`. Binning the drawn display values fails the width and counts. Reformatting the caption numbers client side breaks the exact literal | Implementation, then integrated browser |
| AC2 | Two frames through the same route. A 3 by 1 frame stored `0, 1, 256`, rescale `1` and `0`: `width` is exactly `1.0`, `counts[0]` is 1, `counts[1]` is 1 and `counts[255]` is 1, because the sample `1` sits on the interior edge at `0 + 1 * 1` and belongs to the higher bin. A 2 by 1 frame stored `7, 7`: `counts[0]` is 2, every other entry 0, `width 0`, `min` and `max` both 7. The reply's `counts.length` is 256 and equals `bins`, and the page refuses any reply where they differ (round 1 S6) | The same fixture file, the two cases beside AC1, citing `stats.rs:233` to `:238` and the F-075 rules | An edge rule that sends the boundary sample to the lower bin reads `counts[0] = 2, counts[1] = 0`. A constant frame handled by dividing by the zero width produces a non-finite width or NaN indices, and a constant frame placed in the last bin reads `counts[255] = 2`. A viewer-side binning copy or a 128-bin reply fails the length and index assertions | Implementation |
| AC3 | A 3 by 1 frame stored `-1000, 40, 40` with Pixel Padding Value `-1000`: the reply's `counts[0]` is 2 and `padding_excluded` is 1, `min` and `max` are both 40, and no count is attributable to `-1000`. An all-padding 2 by 1 frame answers 400 through `serve_on`, status 400, `X-Ocelli-Error: histogram`, body `every sample of this frame is a padding value, so there is no histogram`, and the region form's body names the region (round 1 D4) | The padding fixtures beside AC1, citing PS3.3 C.7.5.1.1.2, and the HTTP assert through the `serve_on` helpers at `tests/measure.rs:900` to `:958` | Counting padding into the bins reads `min -1000` and a nonzero count at `-1000`'s bin, and an all-padding frame answered with a zero-count histogram presents absence as data | Implementation |
| AC4 | A 5 by 5 frame, stored value `10 * row + column`, rescale `1` and `0`, with an ellipse mark whose page box is `(0.5, 0.5)` to `(4.5, 4.5)`. The contained centres are the 13 with `(c - 2)^2 + (r - 2)^2 <= 4`, boundary centres included: values `2, 11, 12, 13, 20, 21, 22, 23, 24, 31, 32, 33, 42`. The reply is `count 13`, `min 2`, `max 42`, `width 0.15625`, and `counts` carries 1 at each of indices 0, 57, 64, 70, 115, 121, 128, 134, 140, 185, 192, 198 and 255, all others 0. The sample `12` sits exactly on the edge of bin 64, so it also exercises the higher-bin rule | The ellipse fixture, with the 13 expected indices written out in the test, derived from F-211's centre rule and the F-075 bin rule | A bounding-box walk includes the 12 corner and edge samples the ellipse excludes, the stored value `0` becomes the minimum, the span becomes 44, the width becomes 0.171875 and every index shifts. A walk that skips boundary centres drops the four `d = 4` samples. A walk in page coordinates without the half-pixel shift moves the ellipse and changes the index set | Implementation |
| AC5 | On a drawn histogram, an invert, a rotate, a flip, a zoom, a pan, a W/L drag and a preset (round 1 S4) send no `POST /histogram`, change no bar and no count, and `data-histogram-counts` is byte-identical across all seven, while `data-histogram-band` changes across the W/L drag and the preset (round 1 D6) | `histogram.mjs` with a request counter installed before the first trigger, asserting zero new requests and an unchanged counts attribute across all seven triggers, then the band attribute changing | Re-asking on every window change floods the local process with walks, and a page that bins the windowed display bytes draws a different graph after the same drag, visible as a changed counts attribute where none is allowed | Integrated browser |
| AC6 | Scrub from frame 0 to frame 1 while frame 0's reply is held. Release frame0's held reply after frame1 has drawn but before frame1's settle timer fires. The held reply is dropped, frame 1's graph and caption are drawn after the settle timer, and the caption names frame 1's position. After the reply for frame 1 commits, a scrub back to 0 draws frame 0's graph again. Also ask N, draw M, change W/L to make N's grey key miss, scrub back to N with its preview pending and release the first N reply: it must not commit under M's position. A settled scrub to an already-drawn frame has its reply arrive with `X-Ocelli-Source: held` (round 1 D7) | `histogram.mjs` on a two-frame file, holding the first reply with a delayed route, plus the token check and the source header assertion | A page that commits any reply that arrives draws frame 0's graph and caption over frame 1, the stale-readout defect class. A page that never re-asks leaves frame 0's graph on frame 1. An ask that decodes the frame a second time shows a `decoded` source on a held frame | Integrated browser |
| AC7 | Select a rectangle mark, then delete it while its reply is in flight. The deleted mark's histogram never commits, and the panel draws the current frame's image histogram. Deselecting a mark returns the panel to the image histogram. Selecting a length mark never asks for a region | `histogram.mjs` with the deletion raced against a held reply, plus the selection cases | A revision guard that only checks existence, not revision, commits the deleted shape's counts as if they were the current region's, and a panel without a fallback shows a refusal or an empty graph after a deselection that has a valid image histogram | Integrated browser |
| AC8 | A colour frame answers the colour sentence with no request and no graph. A region past the caps answers the route's `too-large` code. A self-crossing freeform answers `self-intersecting`. A file no longer held answers 410 once and the retry after `ensureFile` succeeds. A colour frame at the route answers 400, code `histogram-colour`, body `a colour frame has no modality histogram`, independent of `region_extent` (F-279 amendment) | The native refusals in `tests/measure.rs`, the browser cases in `histogram.mjs` with a colour file built in the suite | A page that draws three channel graphs for a colour frame invents a sampling-domain decision this story refuses to make, a walk that truncates instead of refusing silently loses samples, and a missing 410 retry leaves the panel dead after a forget | Implementation, then integrated browser |
| AC9 | With a remote frame displayed in the active viewport, after a local graph was drawn: `showRemoteFrame(vp)` bumps the panel generation, cancels the settle timer, clears both canvases, the caption and the note, and writes `Histograms are not available on the remote frame.` to `#histogram-note` before any further input, and no `POST /histogram` is sent (round 2 D3, round 2 D4). Every trigger while the remote frame shows runs the same clear-and-refuse and sends nothing. A reply in flight when the remote frame appears is dropped by the commit step's generation and `remoteDisplayed` re-check. In a two-cell layout, switching the active cell onto the cell showing the remote frame runs the clear-and-refuse and sends nothing. `remoteRelease` bumps the generation and its `showIndex` redraw re-asks, and the local frame's graph is drawn again. Also release an inactive remote cell while another active cell's reply is in flight, and assert a fresh active-cell ask is scheduled after the generation bump | `histogram.mjs` over the F-202 flow with a request counter, a held in-flight reply raced against the display, and a two-cell switch, gated on F-202's landed functions | A panel that keeps asking for `currentImage(vp)` while the remote frame shows draws the local image's histogram over the remote frame, quietly wrong data of exactly the class `CURRENT_SPRINT.md` lines 49 to 51 name. A guard that only hides the canvas but still sends the request still walks the wrong image server side. A bare return without the clear leaves stale counts drawn. A release whose ask is deduplicated against the pre-remote token leaves the panel blank after release. Writing the sentence to `#remote-state` races F-202's seven owned sentences | Integrated browser, waits on F-202 |
| AC10 | An over-cap Content-Length answers400 points before reading the body. The route refuses a wrong `X-Ocelli-Shape` token and a line-shape token with 400 before any decode, refuses a region body that is not points with the existing `points` wording, refuses the image form with a non-empty body with `region_route`'s wording, and answers an `X-Ocelli-Frame` outside Number of Frames with `frame`. A 4097 by 4096 frame's image histogram refuses `too-large` before any sample is read, the same frame `tests/measure.rs:816` to `:828` already builds for `/measure` | Route-level tests in `serve.rs`'s test module at `:4083`, beside the existing route tests, and the big-frame refusal in `tests/measure.rs` | A route that decodes before validating the shape token wastes a decode per malformed ask, an unbounded walk allocates past the cap the process already declares, and a new tracked header name would silently extend the parser's contract | Implementation |
| AC11 | Every existing viewer-browser suite passes with its expectations unchanged, and `cargo test -p ocelli-folder-viewer`, clippy, fmt and the lint, types and prose gates pass | `bin/ocelli.sh test ocelli-folder-viewer`, `bin/ocelli.sh clippy ocelli-folder-viewer`, `npm run lint`, `npm run typecheck`, `bin/ocelli.sh gate prose`, `bin/ocelli.sh gate viewer-browser`, exit codes read from the commands | A new inspector section that breaks an existing selector, or a route name that collides, shows up as a changed existing expectation, which is a named edit at best and a defect at worst | Integrated |
| AC12 | The More matrix row at `more.html:161` moves from Not yet to Implemented and names the limits: monochrome frames, local sources, remote frames and colour frames unavailable, and the 4096 by 4096 walk limit. The `#histogram` section at `more.html:449` to `:464` describes the panel and states that the boundary demo's own panel still reads Histogram unavailable, which stays true. The nav mark at `more.html:232` loses its `not yet` flag. README's viewer prose describes the panel (round 1 N2), with no story ID in product copy | A read of the documents against the implemented behaviour, plus `bin/ocelli.sh gate prose` | An overstated row claiming remote or colour histograms, a row still saying no viewport draws a histogram, or a demo sentence edited to claim the demo has a histogram it does not have | Integration and docs |
| AC13 | In a two-cell layout with different images, activating the other cell re-asks and the graph and caption become that cell's image (round 1 D2). After `resetViewports` the graph is the surviving cell 0's image. After `loadSeries` the graph is the new series' current frame | `histogram.mjs` driving the layout picker, the reset and a series row click, asserting the caption and counts follow | A panel that keeps asking for the previous cell's or series' image is the stale-readout class, visible as a caption naming one position over another image's counts | Integrated browser |
| AC14 | A two-frame enhanced multiframe whose per-frame functional groups carry different Rescale Intercepts (PS3.3 C.7.6.16). Both frames are 2 by 1 and stored `10, 20`, slope `1`, the top-level intercept `-1000`, frame 0's own intercept `0` and frame 1's own `-100`. Frame 0's reply is `min 10`, `max 20`, `width 0.0390625`, `counts` 1 at index 0 and 1 at index 255. Frame 1's reply is `min -90`, `max -80`, the same width and the same two count positions, each from its frame's own stage 1 | The fixture in `tests/measure.rs`, modeled on the enhanced builder at `tests/preview.rs:1569`, one intercept per frame | Applying the top-level rescale to frame 1 reads `-990, -980`, a `min` off by exactly the intercept difference, the sprint's own defect class | Implementation |
| AC15 | A MONOCHROME1 frame with the same stored values, slope and intercept as an AC1-style MONOCHROME2 case has a `counts` array equal to that case's, element for element, and the same `min`, `max` and `unit` | The fixture in `tests/measure.rs`, with the `Spec` builder extended to set Photometric Interpretation | Binning presentation values for MONOCHROME1, inverting the counts or negating the bins, breaks the element-for-element equality | Implementation |
| AC16 | For one ellipse mark on one frame, `/histogram`'s `count`, `min`, `max` and `padding_excluded` equal `/measure`'s `stats` fields for the same mark (round 1 S6) | The fixture in `tests/measure.rs` calling `histogram_region_frame` and `measure_frame` on the same bytes and points and comparing the parsed fields | A histogram walk that diverges from the statistics walk, a second sample rule, shows up as any field disagreeing on the same mark | Implementation |
| AC17 | The band edges per function, on a 2 by 1 frame stored `0, 256`, rescale `1` and `0`, so the domain is `[0, 256]` and `x(v) = v`: a file window of centre `100` width `101` draws LINEAR edges at `49.5` and `149.5` (`c' = 99.5`, `w' = 100`), a `LINEAR_EXACT` file of centre `100` width `100` draws `50.0` and `150.0`, a `SIGMOID` file of centre `100` width `100` draws dashed marks at `50.0` and `150.0` with the centre line at `100`, and a width `401` window at centre `100` draws edges `-100.5` and `299.5` clipped to `0.0` and `256.0` (round 2 N2). On the 2 by 1 frame stored `7, 7` of AC2, whose reply has `min` and `max` both `7`, the same LINEAR centre `100` width `101` window has both edges above min, so the constant-span mapping draws `256.00` and `256.00` (round 2 D5). A sixth file uses the same7,7 constant frame with LINEAR_EXACT centre57 width100: lower edge7 maps0.00 and upper107 maps256.00, never NaN. The bars canvas's `data-histogram-counts` is unchanged by each draw (round 1 D6) | `histogram.mjs` with six files built in the suite, asserting `data-histogram-band` `LINEAR,49.50,149.50`, `LINEAR_EXACT,50.00,150.00`, `SIGMOID,50.00,150.00`, `LINEAR,0.00,256.00` and `LINEAR,256.00,256.00` plus `LINEAR_EXACT,0.00,256.00` | A band computed from the LINEAR formula for every function reads `49.50` where LINEAR_EXACT reads `50.00`, the half and the one the HLD names. An unclipped band draws outside the canvas. A constant-span mapping that divides by the zero span yields NaN and draws nothing, and one that special-cases the constant frame to a full-width band reads `0.00,256.00` where the rule reads `256.00,256.00`. A band drawn into the bars canvas changes the counts attribute | Integrated browser |
| AC18 | A 4097 by 4096 frame that the preview draws, above the 4096 by 4096 walk cap, answers the image-form note literal `This image is larger than the 4096 by 4096 sample walk limit, so there is no histogram.`, never the route's `the frame is larger than this preview will draw` (round 1 D3). A region whose walk exceeds either cap answers the region-form literal `This region is larger than the 4096 by 4096 sample walk limit, or above the freeform work cap, so there is no histogram.` (round 2 S5), reached in the suite by a freeform of 4000 points spanning a 400 by 300 box on a 500 by 400 frame, whose `box_samples * vertices` is `120000 * 4000 = 480000000`, above `FREEFORM_WORK_CAP = 268435456` while the frame's own image histogram walks fine | `histogram.mjs` with a 4097 by 4096 file and the freeform region built in the suite, asserting both note literals, plus the native `too-large` refusals in `tests/measure.rs` for the big frame and the over-cap freeform | Showing the route body would tell the operator the preview cannot draw a frame it is looking at, an image-form literal shown for a region form names the wrong limit set, and a client-side cap that refuses the draw would hide a drawable image | Implementation, then integrated browser |
| AC19 | On the F-216 host, the recorded 2026-11-06 baseline versus a fresh run with this story landed: `viewer.scroll_rate` and `viewer.resident_memory` compare against `ci/bench-baseline.json` with their recorded tolerances, `0.25` and `0.12`, through `node tools/bench/run.mjs --compare viewer.scroll_rate viewer.resident_memory`. No new tolerance and no `--accept` (round 1 D7) | The bench run on the F-216 host class, `darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552`, the class F-216's plan names at `.claude/plans/F-216-design.md:332` and `:338`, where a different host class reports `incomparable` | A histogram ask per scrub step or a second decode per frame would move scroll rate or resident memory outside the recorded bands. A new tolerance would hide a real regression | External, the equipped host. A missing host keeps the row open as a missing observation, the F-245 AC8 precedent |
| AC20 | Hold N's preview, scrub to N within HISTOGRAM_SETTLE_MS of frameN-1's commit so N-1's timer fires during the hold, and hide/show the panel with ]. Scrubbing itself schedules nothing. Zero histogram requests until applyGrey commits N, then exactly one, source held and captionN | histogram.mjs holds the exact file/frame preview and counts requests through timer firing and togglePanel | A schedule-time token without the drawn marker sends Shared for undrawnN | Integrated browser |

Rows AC1 to AC4, AC14, AC15 and AC16 name their fixtures as
written first, with the expected values derived from PS3.3 C.11.1,
C.7.5.1.1.2, C.7.6.16 and the transcribed F-075 and F-211 rules, watched
failing, then passing, then killed by one constant mutation per
`implement-feature.md` section 2.

## Approach

The smallest implementation in the transcribed source, in build order.

1. **The fixtures first.** Write AC1, AC2, AC3, AC4, AC14, AC15 and
   AC16's expected replies into `tests/measure.rs` against the two
   exported compositions as stubs that refuse, watch the assertions fail
   for the named reasons, then implement and watch them pass, then
   mutate one constant, confirm red, revert. The `Spec` builder gains a
   Photometric Interpretation override and the two-frame enhanced
   builder is modeled on `tests/preview.rs:1569`.
2. **The composition and the route.** `HistogramForm`,
   `histogram_json` and `HistogramRefusal` in `measure.rs` reuse
   `decode_held`, `checked_region`, `region_samples`, `region_of` and
   `ocelli_geom::histogram`, with the colour check its own and the
   padding decision on `samples.is_empty()`. `lib.rs` re-exports the
   three names HistogramRefusal,histogram_frame,histogram_region_frame
   beside the existing measure re-export
   (`lib.rs:37`), because `tests/measure.rs:19` imports from the crate
   root. `serve.rs` gains the
   dispatch arm with `retire_request_body`, `histogram_route`, and the
   route-level refusals of AC10.
3. **The panel.** The section markup, the ask flow with the token, the
   drawn marker and its gate, the settle timer and the latest-wins
   pair, the bar drawing with the data attribute, the band overlay and
   its attribute with the constant-span rule, the caption, the refusal
   sentences and the triggers, hooked once each at the choke points S3
   and D2 name.
4. **F-202's two functions.** `showRemoteFrame(vp)` gains the
   generation bump, the settle-timer cancel and the clear-and-refuse
   step with the `#histogram-note` sentence, `remoteRelease` gains the
   generation bump. This is the one part that needs F-202 landed, with
   AC9.
5. **The suite and the registration.** `histogram.mjs` beside the other
   suites, `bin/ocelli.sh` line 70 and the run list updated.
6. **The documents.** More, README, and the LLD entry.

Rejected alternatives, recorded so they stay rejected.

- **Riding the histogram on `/measure`'s reply.** Every measurement
  would carry 256 counts it does not need, the measurement list's
  revision guard would become the histogram's, and an image histogram
  with no mark would still need its own route. Rejected.
- **A page-side binning over the preview's pixels.** A second copy of
  the bin rule in JavaScript, over display values instead of modality
  values, and it would bin the drawn bytes the window already changed.
  Rejected twice over, and AC2 and AC5 are its guards.
- **A streaming two-pass histogram provider in `ocelli-geom`** to avoid
  the sample `Vec` on huge frames. It adds a public function to a landed
  crate for one UI, and the existing cap already declares the
  per-request sample bound `/measure` lives with. Rejected for this
  story.
- **A decode-side histogram for remote frames.** It needs `ocelli-geom`
  in the decode graph, an allowlist edit against D-35's recorded list, a
  decode-budget re-baseline and a new message kind, which is a story of
  its own against F-202's approved surface. Closed by the round 2 lead
  ruling, option (a), under Open questions.
- **A modal sheet instead of an inspector section.** The histogram is a
  while-you-work display beside the window controls it explains.
  Rejected.
- **Reusing `PreviewError::ColourNotApplicable` for the histogram's
  colour refusal.** Its sentence is about window operations, and after
  F-279 the region window no longer refuses colour at all, so the
  histogram's refusal must stand on its own code. Rejected, and the
  reason is the F-279 amendment.

## Dependencies, write ownership and resources

**S1, the start order.** The whole story starts after F-202 and F-245
are both done. F-245 is in-progress and integrated at `ac962c64` with
its idle-host AC8 measurement owed (`docs/sprints/CURRENT_SPRINT.md:13`
and `:45`, read this session). F-202 is approved, not built, and starts
after F-241 per the lead's order (`CURRENT_SPRINT.md:10` and `:43`).
F-075 and F-211 are done (`docs/sprints/BACKLOG.md:249` and `:357`,
read this session). F-279 lands before F-248 per the lead's amendment.

**What waits on F-202 landing, stated exactly.** Two things, both the
remote half. The hooks in F-202's landed `showRemoteFrame(vp)` and
`remoteRelease`, and AC9 with its browser case. The release redraw is
F-202's round 5 amendment, `remoteRelease` redraws the local frame with
`showIndex(vp, vp.viewIndex)` from the cache
(`F-202-design.md` near `:2640`), so the re-ask rides the draw hook and
`remoteRelease` bumps generation, clears the last-issued token and calls scheduleHistogram for the active viewport, even when the released remote cell is inactive. This prevents cancelling another active cell's pending ask without re-arming it. Everything local, the
route, the fixtures, the panel and the documents, is independent of
F-202's internals. Because the story builds after F-202 integrates, the
implementer rebases onto the tree that carries `vp.remoteDisplayed` and
re-reads every `page.html` citation on that base.

**The explicit write set (round 2 S7).** Exactly these files, no
others:

- `examples/folder-viewer/src/measure.rs`, the two compositions,
  `HistogramForm`, `histogram_json` and `HistogramRefusal`.
- `examples/folder-viewer/src/serve.rs`, the dispatch arm and
  `histogram_route`.
- `examples/folder-viewer/src/lib.rs`, only the `pub use measure::{...}`
  re-export at :37 grows HistogramRefusal,histogram_frame,histogram_region_frame, because
  `tests/measure.rs:19` imports from the crate root.
- `examples/folder-viewer/src/page.html`, the panel, the hooks and the
  client-side refusals.
- `examples/folder-viewer/tests/measure.rs`, the fixtures.
- `examples/folder-viewer/tests/browser/histogram.mjs`, new.
- `bin/ocelli.sh`, the suite's registration in the `viewer-browser` run
  list.
- `examples/folder-viewer/src/more.html`, the matrix row, the section
  and the nav mark.
- `README.md`, the viewer prose.
- `docs/lld/cache.md`, the flight sentence's route list.

No `Cargo.toml`, no file under `crates/`, no `packages/`, no other
example file, no sprint data and no ledger is written.

**D8, the concurrent writers.** Extracted this session from each S48
plan's write-set section with one `awk` extraction over
`.claude/plans/F-*-design.md`, and extended by the F-279 amendment:

- `page.html`: F-202, F-247, F-249, F-250, F-263, F-265, F-274, F-275,
  F-279 and F-280.
- `serve.rs`: F-202, F-247, F-250, F-263, F-265, F-277 and F-279.
- `lib.rs`: F-202, F-250, F-263 and F-265.
- `measure.rs` and `tests/measure.rs`: F-263 and F-279.
- `more.html`: F-247, F-249, F-250, F-263, F-265, F-275, F-277 and
  F-280.
- `use.html`: F-202, F-247, F-249, F-263, F-265, F-275, F-277 and
  F-280.
- `README.md`: F-202, F-247, F-249, F-250, F-263, F-265, F-274, F-275
  and F-277.
- `docs/lld/cache.md`: F-275, F-277 and F-279. F-202's plan writes
  `docs/lld/codecs.md` and `docs/lld/dicomweb.md`, not this file.
- `bin/ocelli.sh`, line 70 and the browser run list at `:242` to
  `:256`: nearly every S48 story.

The lead's round 2 list named a subset of these for `page.html` and
`serve.rs`. F-275's plan states "No change to `serve.rs`" outright
(`F-275-design.md:171`), and F-274's plan mentions `serve.rs` only in a
consumer-map row, its write set carries no `serve.rs`. The list above is
the verified one and the rule is the lead's: **the coordinator
orders the writers, and F-248 rebases onto whatever has landed**, so
every `page.html` and `serve.rs` citation is re-read on the landing
base before editing.

### Files that cannot have concurrent writers

The list above is exactly that set. `page.html` is the sprint's
contested file and this story's page work lands after F-202's, per the
dependency. `measure.rs` and `tests/measure.rs` are shared with F-263
and F-279, whose additions are new functions beside the existing ones,
and the file cannot have two writers at once. The coordinator sequences
them, and neither story edits another's functions.

### Exclusive resources

The browser suites run against one started viewer at a time on one port
and the `viewer-browser` gate runs them serially (`bin/ocelli.sh:236` to
`:256`, read this session). The new suite joins that serial list. No GPU
device is opened, no adapter is requested, no wasm build is touched and
the size budgets are untouched, because no crate changes. No ledger is
written by this plan and the implementation writes none either.

## Verification and evidence reuse

Focused checks while implementing, exit codes read from the commands
themselves.

```bash
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh test  ocelli-folder-viewer
bin/ocelli.sh clippy ocelli-folder-viewer
bin/ocelli.sh fmt
npm run lint && npm run typecheck
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate prose
```

`cargo test --workspace` compiles the new fixtures through the `test`
gate, which the floor runs, confirmed against the floor's exclusion case
at `bin/ocelli.sh:607`, which names only `oracle`, `corpus`,
`guards-deep`, `quirk-mutations`, `gpu`, `licences-wheels` and
`viewer-browser` (read this session, correcting round 1's `:611`).
`viewer-browser` is therefore outside the floor and is run by its CI
job, the way the existing suites are, and locally by the same command.
The final required profile is the feature profile on the staged tree at
completion, per the workflow, plus `viewer-browser`, `lint`, `types`,
`prose` and `docs`.

Input and tool identities. The fixtures are synthetic Part 10 bytes
built by the existing `Spec` builders in `tests/measure.rs`, with no
patient attribute and no corpus write. The browser suite uses the pinned
Playwright through `tools/bench/src/viewer_work.mjs` (`ensureViewerBinary`,
`startViewer`, as `readout.mjs` imports them), builds its own small
files with the `setInputFiles` pattern the suites use (for example
`changed.mjs:477`), and never reads `corpus/`. The bench run of AC19 is
`node tools/bench/run.mjs --compare viewer.scroll_rate viewer.resident_memory`
on the F-216 host class.

What invalidates evidence. A change to `histogram_json`, the route, the
walk or the panel's token rules invalidates the affected observations.
The fixtures are tied to `ocelli_geom::histogram`'s transcribed rules,
so a change to that function is a library change with its own review and
re-runs these fixtures. A page change that moves the section's ids
invalidates the browser suite's selectors. A change to `examples/` or
the release profile invalidates the bench comparison's identity, which
is F-216's own rule (`F-216-design.md:334`), and is why AC19's run is
part of this story's evidence rather than a standing green flag.

Performance. The ask is timed by the settle rule and served from the
held frame, a held hit with no second decode because the ask follows the
draw (round 2 D2), and the floor is
AC19's recorded-band comparison, with no new tolerance anywhere. The
histogram is an on-demand request and a panel redraw, both off the
render loop, and no bench subject measures the panel itself:
`tools/bench/subjects.json`'s viewer rows are `viewer.open`,
`viewer.first_image`, `viewer.scroll_rate`, `viewer.window_step`,
`viewer.resident_memory` and `viewer.colour_frame` (read this session),
and none names a histogram. If a later story claims a histogram timing
axis, the subject row is registered first.

Semantic RED and GREEN. Each fixture is written before its code and
observed failing for the named reason, then passing after the repair,
then killed by one constant mutation. The records name the source
identities at each step.

## Boundary and tier

- wasm-bindgen: not touched. No export is added or changed and no crate
  gains an edge to it.
- Pixels across the boundary: no. The counts cross as JSON text, which
  is not pixels, and the panel's canvases are the page's own 2D
  canvases.
- Render-loop allocation: none. The walk and the counts buffer live on
  the native process's request thread for one request, and the page's
  draws happen once per committed reply or trigger, never inside an
  animation-frame render pass. The page reuses its two canvas elements
  for the panel's life.
- unsafe: none. No new unsafe site and the two permitted files are
  untouched.
- Tier A (WebGPU): the panel and the route are identical on every tier.
  The histogram is host arithmetic and DOM drawing, it opens no device
  and reads no resolved tier. Nothing is degraded.
- Tier B (WebGL2): identical, same answer.
- Tier C (CPU): identical, same answer. This is the tier the feature
  actually runs on everywhere, because the provider is the CPU provider
  F-075 landed and the HLD's GPU pass stays F-128's.

All three rows are required and answered. The refusal paths are
tier-independent for the same reason, which is the honest answer rather
than an omitted row.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 to AC4, AC14, AC15 and AC16, the literal counts, edges, constant, padding, ellipse, enhanced and MONOCHROME1 rows, each hand-computed and citing PS3.3 C.11.1, C.7.5.1.1.2, C.7.6.16, `stats.rs`'s transcribed rules and F-211's centre rule, written before the code and mutation-killed | `examples/folder-viewer/tests/measure.rs` |
| unit | AC10, the route's refusals, the shape tokens, the points body, the frame bound, the too-large cap, the empty-walk sentences and the JSON field order | `examples/folder-viewer/src/serve.rs` test module |
| HTTP integration | AC3's 400 with its literal body, through `serve_on` and the existing helpers | `examples/folder-viewer/tests/measure.rs` |
| behavioural browser contract | AC5 to AC9, AC11, AC13, AC17, AC18 and AC20, the token guard, the settle rule, the drawn gate, the selection lifecycle, the colour and remote refusals, the no-re-ask rule, the band attributes and the unchanged existing suites, against the real page and the real route | `examples/folder-viewer/tests/browser/histogram.mjs` |
| external measurement | AC19, the recorded bands on the F-216 host | `node tools/bench/run.mjs --compare viewer.scroll_rate viewer.resident_memory` |
| docs and prose | AC12, the More row, the section, the nav mark, README, no story ID in product copy, the tracked prose rules | The documents and `bin/ocelli.sh gate prose` |

`fixture` is mandatory for the histogram's numbers and is present. The
fixture values derive from the specification, not from the
implementation.

## Parity surface covered

None. `docs/hld/B-parity-surface.md`'s rows are viewport types, tool
classes, blend modes, VOI LUT functions, transfer syntaxes, segmentation
representations, core events and adapters, read this session. This story
establishes no new row and changes no row's count. The reference itself
has no histogram, verified this session with `grep -rli histogram` over
the pinned dist, exit 1, so the More row's Cornerstone column keeps
saying the histogram UI is application work and the Ocelli viewer column
moves to Implemented with the limits named. F-262 owns the inventory.

## Deviations

None. This story departs from nothing: the HLD's histogram mentions are a
tier A kernel this story does not build and a degradation rule this story
satisfies by having no GPU path at all. No tolerance is touched, no gate
is added or disabled, and `scripts/deviation_check.py` needs no new row.
The existing register is unchanged.

## LLD impact

`docs/lld/cache.md`, the flight sentence at lines 302 to 304 that names
the routes sharing the decode flight treatment. It omits `/region`
today (round 1 N3), so the edit reads the direct path, the decode workers and
`/value`, `/measure`, `/region` and `/histogram`, because the new route
answers from the same held-frame decode path and a forget must doom its
in-flight decode the same way.

`docs/lld/public-api.md` is not changed. Its sentence about the React
demo's manipulation section stays true, because the demo is unchanged
and this story changes the showcase, not the demo.

`docs/lld/geometry.md` is not changed. The library rules it records are
unchanged, and a viewer panel is not a geometry rule.

No other `docs/lld/` file describes the viewer's panels or this route.

## User-facing documentation impact

`examples/folder-viewer/src/more.html`, three places. The matrix row at
line 161 moves to Implemented with the limits named: monochrome frames,
local sources, the walk cap, and remote frames and colour frames named
unavailable. The `#histogram` section at lines 449 to 464 is rewritten
to describe the panel, the caption's fields, the padding tally, the
refusal sentences and the demo's own unchanged line. The nav mark at
line 232 loses its `not yet` flag.

`README.md`, the example viewer's feature prose gains the panel's
description (round 1 N2): what the histogram shows, the caption's fields, what
it refuses, that it follows the selection, the active cell and the
series, the band, and the 4096 by 4096 walk limit.

`examples/folder-viewer/src/use.html`, no change, with the reason: its
only histogram mention is the `ocelli-geom` function list at line 851
(`Statistics are roi_statistics and histogram`), which stays true, and
the panel is a viewer feature documented in README and more.html per
round 1 N2. The `implement-feature.md` section 7 name search still runs over it
and any stale sentence it finds is fixed in the diff.

The inline script and style hashes of the touched pages are re-derived
automatically by `csp.rs` and are never written by hand.

## Open questions

None open. The one material question was ruled by the lead in round 2
and is closed here. Everything else in this plan is decided above and is
revisable by the coordinator at approval without structural cost.

- **A histogram for remote frames. CLOSED, LEAD RULING, round 2:
  deferred, option (a).** The panel refuses a remote frame in this
  story, the refusal sentence stays on `#histogram-note`, and the More
  row names the gap. The rejected option (b) was to compute it decode
  side: `ocelli-geom` in the decode-worker feature, a new
  `frame_histogram` export in F-202's `remote.rs`, a new message kind, a
  D-35 allowlist entry naming `ocelli-geom` and the closure it
  resolves, and one more `ci/wasm-decode-size.json` re-baseline through
  F-202's accept path, which would add roughly a week and make this
  story a writer of F-202's recorded allowlist and budget in the same
  sprint F-202 lands. The ruling's reason is the round 1
  recommendation's: the refusal is honest, the local workflow is
  complete without it, and the allowlist and budget churn is the kind
  of change that should not ride a UI story. Affects AC9, AC12 and the
  docs row. Deferral cost, the remote workflow has no histogram until
  the follow-up lands, which the More row states. **Follow-up backlog
  row, for the coordinator to file at F-202's integration:** an E38
  story, S49 or later, depending on F-202, "Remote frame histograms,
  decode side: a `frame_histogram` export in `remote.rs`, the
  `ocelli-geom` D-35 allowlist entry and the
  `ci/wasm-decode-size.json` re-baseline, with the panel's remote
  sentence replaced by the decode-side graph and a browser AC over the
  F-202 flow". This plan does not file it, because backlog rows are
  written by `/complete-feature` and the coordinator, not by a design
  plan.

Two routine choices are stated here so they are visible without being
questions. The bin count is 256 and the window band is included, both
under What the specification does not cover, and either can be dropped
at approval by deleting a sentence and its observation.
