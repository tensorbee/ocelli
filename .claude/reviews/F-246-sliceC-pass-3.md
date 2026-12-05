F-246 slice C, pass 3: 2 defects, 2 smells, 2 nitpicks. Verdict: not clean.

# F-246 slice C, independent review, pass 3

Commit a5023fe7, fix round 2, read as `git show a5023fe7` against
.claude/reviews/F-246-sliceC-pass-2.md and the rulings at the end of
.claude/plans/F-246-design.md. Review only. Every mutation below was
restored with `git checkout`, the probes ran from a scratch directory
outside the worktree against the release viewer built from this tree, and
no tracked file was changed apart from this report. The `target/` that
`cargo test` and the gate created at the worktree root was removed.

## Pass 2 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Partly closed | `displayTargetRefusal` (`page.html:7151`) is called at the choice (`:6977`), the gesture (`:9833`), the link (`:15361`), one to one (`:9049`) and the pump's send point (`:6799`). Probes of all five hold, below. Two send paths outside the pump do not call it, D1 below, and the ratio change re-lays the kept raster, D2 below. |
| D2 | Closed | `renderLens` also refuses on `vp.grey.interpMode != null` (`:11063`). Mutation: the second term removed, view-tools.mjs red, "race refused false with the misread disc byte 0", "AC2: the lens's linear-unavailable case does not hold". |
| D3 | Closed | The row settles Linear at fit before the series change. Mutation: the three reset lines in `loadSeries` removed, interpolation.mjs red at `:1111`, "the new series starts at Nearest", '1' !== '0'. |
| S1 | Closed | Mutation: `rotation: vp.rotation` removed from the window trial view, interpolation.mjs red at `:713`, "the window trial's own request carries the committed Linear", null !== '1'. |
| S2 | Closed | README and Use now state the lens refusal under Linear and its return on Nearest, matching More. |
| N1 | Closed | The race row's comment names the choice epoch that drops the reply. |
| N2 | Closed | `renderLens` clears its own sentence when the lens shows again (`:11142`). Mutation: the clear removed, view-tools.mjs red, "sentence cleared false". |

## Probes of the five cap paths

32x32 ramp (8x + 5y) mod 256, identity window, 2x2 grid, DPR 1, fit 12.61,
preview requests captured at the route.

- **Choice at scale 504.4.** Nearest cell zoomed by `zoomCentre(vp, 4)`
  three times, then Linear chosen through the real select: select "0",
  interpolation 0, trial null, scale and 32x32 backing unchanged, stage
  shown, no fault, centre byte 208 = (8 * 16 + 5 * 16) mod 256, status the
  cap sentence, no request sent. Fit then Linear commits at 404x404.
- **Linked zoom.** Cell 1 committed Linear at fit, cell 0 Nearest, zoom link
  on, `zoomCentre(cell 0, 4)` three times: cell 1 follows to 50.44 and
  201.75 and stays at 201.75 on the third with the cap sentence, its 6456
  square reply landing later, stage shown. A real `+` key press refuses the
  same way. Over-cap requests: none.
- **One to one.** A 700x1000 frame with Pixel Spacing 1\100, whose
  identity target is 70000 by 1000. Linear committed at fit (1104x16),
  then `\`: the view stays fit at the same backing with the cap sentence,
  no request. Under Nearest `\` is admitted, and Linear chosen there refuses
  through the choice with select "0".
- **Device pixel ratio change.** Linear at scale 201.75 (target 6456
  square), then the ratio set to 2 through CDP followed by a clipped
  capture, as one-to-one.mjs's `changeRatio` does: the pump sends nothing
  and the status reads the cap sentence. The rest is D1 and D2 below.

## Defects

**D1. After a ratio change the window drag and the window choice still put
over-cap requests on the wire.** The pump's send point refuses, but
`scheduleLive` (`page.html:9762`) and `chooseWindow`'s trial (`:9299`)
build their requests through `requestGrey` and `fetchGrey` without
`displayTargetRefusal`. In the state above a W/L drag sent nine requests at
12912 by 12912, every one answered 400 by the server and swallowed by
`scheduleLive`'s `catch {}`, and `chooseWindow` with an override sent one
more, also 400. In my probe the stage stayed shown, no fault, centre byte
202 unchanged, so the bytes of the last usable frame were kept. What was not
kept is the label: after the drag ends the corner reads "WW 332.8 WL 76.8
manual" with `draftWindow` and `overrideWindow` both null over pixels drawn
at WW 256 WL 128, and it stays so until the next layout (setting the ratio
back to 1 restores "WW 256 WL 128 Window 1"). The sentence line shows the
server's own refusal text. Judged against the ruling: "a Linear request
over the capacity limit refuses before any geometry changes" does not hold
for these two paths, because the request is not refused by the page at all
and reaches the server. I did not reproduce the stage hiding the lead
describes, but had it hidden, it would break "keeping the last usable
frame", since a hidden stage shows no frame at all, whatever the held
bytes are. The corner naming a window the screen does not show is the same
quietly wrong reading the frame is meant to avoid. The fix is the same
`displayTargetRefusal` at those two request builders, or at `requestGrey`
where every display header is written (`:7752`), so no path can send what
the pump refuses.

**D2. The ratio change refusal keeps the bytes but halves the picture.**
`layoutViewport` lays a display reply at `grey.width / ratio`
(`page.html:8515-8517`), so after the refused ratio change the kept 6456
square raster lays out at 3228 CSS pixels while `vp.scale` stays 201.75 and
the zoom label still reads 1600%. The same state under Nearest keeps 6456
CSS pixels, because a source-size reply lays out at the picture extent. The
ink layer follows the canvas, so marks stay registered, but the picture on
screen is at half the zoom it names. README, Use and More say the cap
"refuses with its named sentence before any geometry changes, at ... a
device pixel ratio change alike, each keeping the committed mode and the
last usable frame", and for the ratio change the displayed geometry does
change. A ratio change cannot itself be refused, so either the kept raster
must keep its last laid-out CSS extent while the refusal holds, or the
documents must say what the ratio change does to the picture.

## Smells

**S1. The link row does not pin the linked cell's scale.** Mutation:
`copyZoom`'s refusal (`page.html:15362`) disabled, interpolation.mjs stays
green. The pump's send point still refuses the request, so the backing and
bytes the row asserts hold, but the geometry does not: probe under the same
mutation, cell 1's scale goes to 504.375 and its label to 4000% while the
canvas stays at 1614 CSS pixels. The row records `targetScale` and never
asserts it, and its comment says "the linked cell keeps its own scale".
The choice row is green with the choice's own check disabled for the same
reason, though there no geometry changes, so only the link row is vacuous on
its claim.

**S2. No rows for one to one or the ratio change.** Both paths are named
in the commit, the comments and the three documents, and both held in my
probes, but no suite row drives either, so removing the check in
`enterOneToOne` (whose absence would enter one to one and leave the refusal
to the pump, after the mode has changed) or regressing the ratio path would
stay green. The over-cap requests of D1 would also be visible to the
route capture the suite already has.

## Nitpicks

**N1. The cap sentence outlives the refusal on the status line.** After
the choice probe's fit retry commits Linear at 404x404, after Nearest one to
one is admitted, and after the ratio returns to 1, the status still reads
"The display target is larger than this preview will draw." Pass 2's N2
fixed the same shape for the lens sentence.

**N2. A linked one to one refuses silently.** `copyZoom` calls
`enterOneToOne(vp, false)`, which returns on the cap with no sentence, by
reading (`page.html:9050-9052`), while the documents list "a linked zoom"
among the paths that refuse "with its named sentence". The linked free zoom
does show it.

## Mutations

- D2 lens guard, the held-raster term removed: red, view-tools.mjs "race
  refused false with the misread disc byte 0".
- D3 series reset, the three lines removed: red, interpolation.mjs `:1111`.
- S1 rotation removed from the window trial view: red, interpolation.mjs
  `:713`.
- N2 lens sentence clear removed: red, view-tools.mjs "sentence cleared
  false".
- D1 choice check disabled (`:6978`): green, the pump's send point refuses
  in the same task.
- D1 link check disabled (`:15362`): green, S1.

## JavaScript arithmetic

None added. `displayTargetRefusal` compares the integer product of the
extent `displayRequestFor` already derives against 8192 * 8192. The view-
tools race row's expected byte 128 checks by hand: PS3.3 C.11.2.1.2.1 with
centre 40, width 400 at 40 HU, ((40 - 39.5) / 399 + 0.5) * 255 = 127.82,
rounded 128.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c-rev`:

- `cargo test -p ocelli-folder-viewer`: 643 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean,
  apart from the `ritk-codecs` dependency's four unused functions.
- `cargo fmt --all --check`: clean.
- `npm run lint` and `npx tsc --build --force`: clean.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `node examples/folder-viewer/tests/browser/interpolation.mjs`: green, 24
  cases.
- `node examples/folder-viewer/tests/browser/view-tools.mjs`: green, the
  lens race row live.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, both suites reached in the
  arm. Its run left a `target/` at the worktree root, removed.
- `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean over 2117 files.
- The duplicate declaration scan of page.html: clean.

F-246 slice C, pass 3: 2 defects, 2 smells, 2 nitpicks.

Verdict: not clean. D1 leaves the window drag and the window choice
sending over-cap requests the page never refuses, with the corner naming a
window the screen does not draw, and D2 leaves the ratio change re-laying
the kept frame at half the zoom it names while the documents say no
geometry changes.
