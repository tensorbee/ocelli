F-246 slice C, pass 1: 6 defects, 4 smells, 2 nitpicks. Verdict: not clean.

# F-246 slice C, independent review, pass 1

Commit c4ad49dc, the sprint merge a62e2d7f and the fixture fix 858cbaa7 on
work/f-246-c-glm-s49, read as `git diff 20e5d5a0..HEAD -- examples/folder-viewer
README.md bin/ocelli.sh` minus what sprint/s49 brought in, which is
`git diff c4ad49dc^ c4ad49dc` plus the two conflict resolutions and 858cbaa7.
Review only. Every mutation below was restored with `git checkout`, the probes
ran from a scratch directory outside the worktree, and no tracked file was
changed apart from this report. A `target/f216-runs` directory that
`cargo test` created at the worktree root was removed.

## Size

The four release modules were rebuilt here with
`CARGO_TARGET_DIR=.../target-f246c-rev-wasm`, then
`python3 scripts/pin_and_size_check.py --with-size`, no accept flag. It prints OK.

| Module | Bytes | Ceiling | Headroom |
|---|---:|---:|---:|
| render | 2,222,816 | 2,317,649 | 94,833 |
| decode | 2,430,504 | 2,551,302 | 120,798 |
| decode gzip | 1,041,426 | 1,092,972 | 51,546 |
| video | 3,092,466 | 3,247,089 | 154,623 |
| mpeg2 | 3,184,495 | 3,336,838 | 152,343 |

## Hand arithmetic

The plan's fixtures, recomputed:

- AC1. Identity LINEAR_EXACT centre 127.5 width 255 (PS3.3 C.11.2.1.3.2)
  gives y = ((x - 127.5) / 255 + 0.5) * 255 = x. Target 1x1 maps device
  (0, 0) to corner-origin (1, 1), Linear index (0.5, 0.5), weights all 0.25:
  0.25 * (0 + 100 + 200 + 255) = 138.75, byte 139. Nearest takes texel (1, 1),
  255. Right.
- AC2. Target 4x4 pixel (1, 2) maps to corner-origin (0.75, 1.25), index
  (0.25, 0.75), weights (0.1875, 0.0625, 0.5625, 0.1875):
  6.25 + 112.5 + 47.8125 = 166.5625, byte 167. Swapped, tx 0.75 and ty 0.25,
  weights (0.1875, 0.5625, 0.0625, 0.1875): 56.25 + 12.5 + 47.8125 = 116.5625,
  byte 117. Right.
- AC12. Under the identity, 255 (mask) and 128 at index 0.5 blend to 191.5,
  byte 192. The corrected invert control, stored 100 at centre 100 width 255:
  (100 - 100) / 255 + 0.5 = 0.5, times 255 is 127.5, exact. Nearest rounds 128
  and inverts to 127, Linear inverts to 127.5 and rounds once to 128. Right.

Those fixtures live in the native suites (`crates/ocelli-render/tests/
interpolation.rs:38` and `:53`, `tests/cpu.rs:560` and `:600`,
`examples/folder-viewer/tests/preview.rs:10828`, `:11057`, `:11071`, `:11232`).
`interpolation.mjs` uses none of them. It writes its own ramps and derives
every expected byte from the stored values through a binary32 mirror of
PS3.3 C.11.2.1.2.1's LINEAR window and blend_points' weight order, never from
the draw. The window it uses, centre 128 width 256 on 8-bit data, is the
identity: c' = 127.5, w' = 255, y = x. Spot check from the run's own
observations: the fit leg's cell is 551 by 403.5, scale 403.5 / 32, target
round(403.5) = 404 square. Device (17, 21) maps to corner-origin
(1.38614, 1.70297), index (0.88614, 1.20297), corners 5, 13, 10, 18 from
(8x + 5y) mod 256, weights 0.09075, 0.70628, 0.02311, 0.17986, blend 13.10,
byte 13, which the canvas drew. Devices (5, 9) and (26, 3) map to index
x = -0.064 and y = -0.223, outside, opaque black, which the canvas drew.

## Defects

**D1. Linear back to Nearest never commits.** `chooseInterpolation`
(`page.html:6924`) sets `interpTrial = { mode: 0 }`. `displayRequestFor`
(`:7093`) returns null for mode 0, so the reply is a source-size reply with
`interpMode: null` (`:7756`), and `adoptGrey` commits only when
`grey.interpMode != null` (`:6993`). Nothing else clears the trial. Probe on
this tree, a 32x32 ramp: after choosing Linear the cell reads select "1",
interpolation 1, backing 541x541. After choosing Nearest it reads select
"1", interpolation 1, trial `{mode: 0}`, backing 32x32. The canvas draws
Nearest under a selector that says Linear, and the lingering trial keeps
every later draw Nearest. This violates the state transitions row "Settled
Linear, choose Nearest: invalidate once, draw once, visible selector follows
committed state". The suite never switches a Linear viewport back, so it
cannot see it.

**D2. A new series keeps Linear.** `loadSeries` (`page.html:5939` onward)
resets zoom and window but never `interpolation` or `interpTrial`. The only
reset is the remote activation (`:2540`). Probe: Linear on series 1, then
`loadSeries(viewports[0], <series 2>)`, reads select "1", interpolation 1,
display backing 541x541 on the new series. The plan says "A new series
starts Nearest" twice (What the specification does not cover, and the
New series row of the state transitions).

**D3. The merge leaves F-283's lens reading the wrong cells under Linear,
and the gate red.** `lensSource` (`page.html:10899`) paints `vp.grey` at
`grey.width` by `grey.height`, and `renderLens` draws it through a transform
in source image coordinates. Under Linear `vp.grey` is the target raster, so
the lens addresses raster pixels with source coordinates. Probe, lens centred
at image point (16.5, 16.5), stored (8 * 16 + 5 * 16) mod 256 = 208: under
Nearest the lens centre reads 208, under Linear it reads 6. F-283's AC2 also
owes "With F-246's linear display interpolation selected the lens reports
linear unavailable in the lens with a named sentence and keeps sampling
nearest", and nothing implements it. F-283's tripwire at
`view-tools.mjs:1833` fires on this tree: run alone it exits 1 with "AC2: an
interpolation control exists, so the lens's linear-unavailable sentence is
reachable and this open row must become a live case", and
`bin/ocelli.sh gate viewer-browser` FAILS there, so the suites after
view-tools.mjs in that arm, interpolation.mjs among them, did not run in the
gate. The F-246 magnifier path was rescaled for the raster (`:10814-10815`),
the lens was not. Planar rotate's rows and every other view-tools row pass.

**D4. An overlarge target blanks the cell, after the geometry changed.**
Nothing in the page checks the 8192 by 8192 cap before a zoom commits, and a
`too-large` reply reaches `pumpMain`'s fault branch, which calls `showFault`
(`:8796`), hiding the stage. Probe: Linear on a 32x32 image, `zoomAt` by 4
then 4 again from fit 16.9 reaches scale 270.5, target 8656 square, and the
cell reads fault "the display target is larger than this preview will draw",
stage hidden. The zoom clamp is 40 times fit (`:9722`), so any image reaches
this at about 16 times fit. The plan says "An overlarge target refuses before
changing view geometry or mode" and the Unsupported row "No configuration or
canvas mutation". README, Use and More all say the refusal comes "before
anything changes, each keeping the last usable frame", which is false.

**D5. The page side of the remote error restore is untested and the
retryable path fails the owner.** The lead amendment puts "The page's
interpolation generation paired with F-202's remote source generation, and
the generation-tagged error restore" in `src/page-remote.test.ts`, and the
plan names "retryable blit failure, status, successful retry with both
selector and pixels checked, and an old failure racing a newer intent". The
slice adds only `updateInterpControl` to that harness, so no row drives
`remoteChooseInterpolation` or the restore branch at `page.html:4130-4146`.
By reading, that branch runs `remoteFailOwner` unconditionally after a
retryable refusal (`:4147`), which sets `frameFailed` (`:2721`), and every
later batch for the owner returns early, so the re-pended trial is never
sent and the selector keeps the dispatched Linear over the old pixels. The
plan's "keep the pending intent, trial generation and prior pixels, then
retry that same trial" does not hold.

**D6. AC9's RGB half does not detect a missing Linear.** The colour leg
(`interpolation.mjs:1206-1226`) asserts the trial envelope, the selector and
the four unchanged quadrant interiors, none of which depend on the worker
drawing Linear. Mutation: `render-worker.js:1685` set to pass 0 to
`setCpuInterpolation` whenever the publication is not monochrome. The suite
stays green. AC9 requires the RGB frame to publish changed pixels after a
settled Nearest, as the monochrome leg does through its checksum and border
ramp.

## Smells

**S1. The window trial's view has no rotation, so its display request is
null after the merge.** `chooseWindow` (`page.html:9230-9238`) builds the
trial view without `rotation`. Merged `fitScale` passes it to
`rotatedExtents`, `((undefined % 180) + 180) % 180` is NaN, the scale is NaN
and `displayRequestFor` returns null. Probe: the view the trial builds gives
`displayRequestFor` null and the same view with `rotation: 0` gives
[1, 541, 541]. Before the merge the same omission read as turned, the wrong
extent on a non-square image. The trial therefore validates a source-size
request while the commit's showIndex draws the display request, which
contradicts the comment at `:9230` and costs a second preview request per
window choice. Mutation: forcing the trial's `interpolation: 0` stays green.

**S2. AC1's browser half is absent.** AC1's observation is "Native fixture
and real local browser canvas". The canvas never draws the 2x2
[[0, 100], [200, 255]] fixture at target 1x1, so the 139 against 255 that
rejects a CSS-only selector is proven natively only.

**S3. Nearest under minification is the browser's filter.**
`layoutViewport` keeps `imageRendering = "auto"` when
`scale * min(aspect) * dpr < 1` (`page.html:8414`), so a Nearest-labelled
viewport of an image drawn smaller than its source is smoothed by the
browser. The plan's problem statement names exactly this disconnection.
Nearest never sends a display request, so no native texel_of draw covers it.

**S4. AC11's local video refusal is not observed anywhere.** The selector's
"Not available on a video frame." branch (`page.html:6928`) has no browser
or vitest row, and the suite header's appeal to the Rust SecondInterpolant
suites covers the render graph, not this sentence.

## Nitpicks

**N1. The fit legs verify one interior pixel each.** At the 404 target two
of the three sample points fall in the outside band and read black, and the
rotation, flip and linked-zoom legs assert no pixel at all.

**N2. The AC8 readout's `/128/` match is loose.** It passes on any text that
contains 128, and column 65's value is 130, so the claim "the value is the
centre texel's own stored value" is not what it checks.

## Mutations

- Mode routing, `X-Ocelli-Interpolation` forced to "0" (`page.html:7677`):
  red, "the Linear draw blends the display floats at (26, 3)".
- Trial commit, `vp.interpolation = grey.interpMode` removed (`:6994`): red,
  `waitDisplayReply` times out at `interpolation.mjs:656`.
- Live drag path, trial requests drop the display request (`:7675`): red,
  "the dragged window's request carries the committed Linear".
- Window trial path, `interpolation: 0` in `chooseWindow`'s view (`:9234`):
  green, see S1.
- Worker colour path, see D6: green.

## Merge and fixture fix

`fitScale(vp, columns, rows)` keeps F-246's parameters and F-283's
`rotatedExtents`, and is right for every caller that carries a rotation.
858cbaa7's `cssScaleX: 1, cssScaleY: 1.4` match `layoutViewport`'s definition
for a source-size reply outside one-to-one: `cssScaleX = drawnW / imageWidth`
with `drawnW = pictureW = imageWidth * scale * aspectX`, so scale 1 and
aspects 1 and 1.4 give 1 and 1.4. The more.html union keeps both paragraphs
once.

## JavaScript arithmetic

None added. The one-to-one display branch copies at integer indices with
quadrant permutations and flips, the magnifier draws with smoothing off,
and `displayRequestFor` derives extents only. The legacy nearest gather
stays for source-size replies.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c-rev`:

- `cargo test -p ocelli-folder-viewer`: 643 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean,
  apart from the `ritk-codecs` dependency's four unused functions.
- `cargo fmt --all --check`: clean.
- `npm run lint` and `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 598 of 598 in 9 files.
- `node examples/folder-viewer/tests/browser/interpolation.mjs`: green, all
  19 cases.
- `node examples/folder-viewer/tests/browser/view-tools.mjs`: exit 1, D3.
- `bin/ocelli.sh gate viewer-browser`: FAILED at view-tools.mjs, D3.
- `python3 scripts/guard_census.py`: 1769 refusals, 0 watched by nothing.
- `bin/ocelli.sh gate guards` and `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean.
- The duplicate declaration scan of page.html: clean.
- Registration: `interpolation.mjs` is in the viewer-browser arm
  (`bin/ocelli.sh:364`) and its description names it and F-246.
- Docs: no story ID in a fixed status sentence and no stale absent-selector
  claim. The false sentences are D4's refusal claim and More's "the selector
  always shows the committed state", which D1 contradicts.

F-246 slice C, pass 1: 6 defects, 4 smells, 2 nitpicks.

Verdict: not clean. D1 and D2 break the plan's state transitions, D3 is a
merge regression that leaves the gate red, D4 contradicts the plan and the
three user documents, and D5 and D6 leave acceptance rows unproven.
