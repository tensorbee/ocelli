F-246 slice C, pass 4: 2 defects, 1 smell, 2 nitpicks. Verdict: not clean.

# F-246 slice C, independent review, pass 4

Commit e73348a9, fix round 3, read as `git show e73348a9` against
.claude/reviews/F-246-sliceC-pass-3.md and the rulings at the end of
.claude/plans/F-246-design.md. Review only. No tracked file was changed
apart from this report. Every mutation was applied to the served page text
only, through a Playwright route over `/` in a scratch copy of
interpolation.mjs whose rows are otherwise verbatim, so the worktree was
never edited. The copy ran green unmutated as the control. The probes ran
from a scratch directory against the release viewer built from this tree.
The `target/` at the worktree root that the gate left was removed.

## Pass 3 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed | `onPointerMove` (`page.html:10153`), `scheduleLive` (`:9809`) and `chooseWindow` (`:9332`) now ask `displayTargetRefusal`. Probe below: no over-cap request, corner true. Mutations: the move guard removed, red, "the corner keeps naming the window actually drawn". The choice guard removed, red, "the window choice sends no display request over the cap". Both drag guards removed, red, "the window drag sends no display request over the cap". The `scheduleLive` guard alone removed stays green, S1 below. |
| D2 | Closed | `layoutViewport` keeps the picture extent while the refusal holds (`:8523`). Probe: 6456 CSS at ratio 2 over the 6456 backing, scale 201.75, label "Zoom 1600%". Mutation: the condition forced true, red, "the kept raster keeps its CSS extent at the named zoom". |
| S1 | Closed | The link row asserts `targetScale` and the zoom label. Mutation: `copyZoom`'s free refusal (`:15424`) disabled, red, "the refused link keeps the linked cell's own scale". |
| S2 | Closed | The ratio row and the G page's one-to-one rows exist. Mutations: `enterOneToOne`'s check (`:9068`) disabled, red, "the refused one to one keeps the fit mode". The pump's send-point check (`:6800`) disabled, red, "the kept raster keeps its CSS extent at the named zoom". The ratio row runs on cell 1, whose series holds one image, which is how D1 below stays unseen. |
| N1 | Closed | The clear at `:8664`. Mutation: `&& false` added, red, "the cap sentence clears when the fit retry commits". |
| N2 | Closed | `copyZoom` refuses the linked one to one with the sentence (`:15408`). Mutation: the check disabled, red, "the linked one-to-one entry refuses with the named sentence". |

## Probes

The 32x32 ramp series of four images (8x + 5y + 40k) mod 256, plus the
one-image B series, in a 2x2 grid, DPR 1, preview requests and statuses
captured at the route. Cell 0 is committed Linear at fit, then
`zoomCentre(vp, 4)` twice gives scale 201.75 and a 6456 square target,
centre byte 202.

- **Pass 3's D1, repeated on cell 0.** Ratio set to 2 through CDP with
  a clipped capture, as `changeRatio` does: status the cap sentence, no
  request. A W/L drag of nine steps, then `chooseWindow` with an override
  of c90 w280: zero requests, corner "WW 256 WL 128 Window 1" throughout,
  centre byte 202, stage shown, draft and override null.
- **The ratio change during a live drag.** The drag starts at ratio 1 and
  its live paint lands, centre 224, corner "WW 332.8 WL 76.8 manual". The
  ratio goes to 2 mid-drag and the drag continues and ends. No request is
  sent, the commit refuses, and the corner keeps "WW 332.8 WL 76.8 manual"
  over pixels drawn at that window: ((201.5 - 76.3) / 331.8 + 0.5) * 255 =
  223.7, rounded 224 by C.11.2.1.2.1. The corner names the drawn window,
  as the documents say.
- **Pass 3's D2.** As above: CSS 6456 at ratio 2 and back at 1, label 1600%.
- **A scroll in the refused state.** D1 and D2 below.

## Defects

**D1. The prefetch sends over-cap display requests in the refused state.**
`showIndex` calls `schedulePrefetch(vp)` (`page.html:6710`) before the pump
reaches its send-point check, and `schedulePrefetch` builds each
neighbour's request through `requestGrey(image, { view: vp, ... })`
(`:7899`) with no `displayTargetRefusal`. In the probe at ratio 2 one
ArrowDown put three requests on the wire at 12912 by 12912, all answered
400 and swallowed by the prefetch's `catch(() => {})`. Item 4 of this
pass, every caller of the display request builder: `requestGrey`
(`:7720`) is the only writer of the display headers, and its callers are
the thumbnail (`:5928`, `PLAIN_VIEW`, which derives no display request),
the pump (`:6810`, checked), the prefetch (`:7899`, not checked), the
tiles (`:8138` for video, which derives none, and `:8141`, not checked but
bounded by the tile box times the ratio), the window trial (`:9400`,
checked) and the live drag (`:9825`, checked). So the round's comment "no
path can send what the pump refuses" (`:9807`) does not hold for the
prefetch. The ratio row cannot see it because cell 1's series holds one
image.

**D2. A scroll in the refused state is lost when the refusal clears.** The
pump's send-point refusal (`:6800-6808`) breaks with `viewIndex` already
advanced and raises no owed draw. When the ratio returns to 1, the layout
re-derives a 6456 target that the held grey matches, and
`syncDisplayDraw` returns without a pump because `paintedImage` is not the
current image (`:6924`). Probe: at ratio 2, ArrowDown leaves `viewIndex`
1 over the painted image 0, corner "Image 1 / 4". The ratio returns to 1,
8 seconds pass, no request is sent, and the N1 clear empties the status
line, so the cell looks recovered. The next ArrowDown draws "Image 3 / 4",
centre 26, and image 2 is never shown. Against the D4 ruling the cell
keeps its last usable frame, but the documents' "the sentence leaves the
status line when the refusal no longer holds" now announces a recovery
that has not happened, and the stack skips an image without saying so. No
row scrolls in the refused state.

## Smells

**S1. The `scheduleLive` guard has no row.** With the move handler's
guard in place, removing the guard at `:9809` stays green, because the row
refuses at the first move and no draft exists for `scheduleLive` to send.
Its comment names the case it exists for, a refusal that begins after the
drag did. My mid-drag probe exercised that case and saw no request, but no
suite row drives it.

## Nitpicks

**N1. `enterOneToOne`'s comment is stale.** `:9062-9066` still says "A
linked target keeps its own mode and shows no reason". Since this round,
`copyZoom` refuses a linked over-cap target with the sentence before
calling it.

**N2. The device-size sentence does not cover the refused ratio state.**
README, Use and More say the canvas "lays out at the target's exact
device-size extent so the browser adds no second filter". While a ratio
refusal holds, the kept 6456 raster is laid out at 6456 CSS pixels at
ratio 2, so the pixelated canvas shows each target pixel as 2x2 device
pixels. The values are unchanged and the zoom label is true. The same
documents' new clause "keeps the kept frame laid out at the zoom its label
names" is accurate, but no sentence says the picture is at the old device
density until the refusal clears.

## The G fixture by hand

Pixel Spacing 1\100 is, by PS3.3 10.7.1.3, row spacing 1 mm (between
adjacent rows, vertical) then column spacing 100 mm (between adjacent
columns, horizontal). `preview.rs:2870` keeps that order as row and
column, and `greyAspect` (`page.html:5944`) gives x = 100 / 1 = 100 and
y = 1 / 1 = 1. The one-to-one branch of `displayRequestFor` (`:7195`)
gives round(700 * 100 / 1) = 70000 columns by 1000 rows, so 70,000,000
device pixels against 8192 * 8192 = 67,108,864, which is over by
2,891,136. The implementer's identity and its refusal hold.

## Mutations

All applied to the served page text in the scratch suite copy, one at a
time:

- Drag move guard (`:10155`) removed: red, "the corner keeps naming the window actually drawn".
- `scheduleLive` guard (`:9809`) removed: green, S1.
- Both drag guards removed: red, "the window drag sends no display request over the cap".
- `chooseWindow` guard (`:9332`) removed: red, "the window choice sends no display request over the cap".
- Layout extent guard (`:8523`) forced true: red, "the kept raster keeps its CSS extent at the named zoom".
- Status clear (`:8664`) disabled: red, "the cap sentence clears when the fit retry commits".
- Linked one-to-one refusal (`:15409`) disabled: red, "the linked one-to-one entry refuses with the named sentence".
- `enterOneToOne` refusal (`:9068`) disabled: red, "the refused one to one keeps the fit mode".
- Linked free refusal (`:15424`) disabled: red, "the refused link keeps the linked cell's own scale".
- Pump send-point refusal (`:6800`) disabled: red, "the kept raster keeps its CSS extent at the named zoom".

## JavaScript arithmetic

None added beyond the comparisons `displayTargetRefusal` already makes.
The layout guard selects between two extents that were already derived and
rounds nothing new.

## Checks

With `CARGO_TARGET_DIR=.../target-f246c-rev`:

- `cargo test -p ocelli-folder-viewer`: 643 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
  exit 0, apart from the `ritk-codecs` dependency's four unused functions.
- `cargo fmt --all --check`: clean.
- `npm run lint` and `npx tsc --build --force`: clean.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `node examples/folder-viewer/tests/browser/interpolation.mjs`: green, 27
  cases.
- `node examples/folder-viewer/tests/browser/view-tools.mjs`: green.
- `bin/ocelli.sh gate viewer-browser`: the first run failed in corners.mjs,
  "enhanced frame3: exact held request admission timed out" (`:371`), a
  Nearest ArrowDown path this commit does not touch. corners.mjs then ran
  green twice on its own and the gate's second run was ALL GREEN, with
  both F-246 suites reached. The failure is recorded as a load flake and
  not as a finding.
- `bin/ocelli.sh gate docs`: green.
- `python3 scripts/prose_check.py`: clean over 2118 files.
- The duplicate declaration scan of page.html: clean.

F-246 slice C, pass 4: 2 defects, 1 smell, 2 nitpicks.

Verdict: not clean. All six pass 3 findings are closed, and each guard but
one goes red when it is reverted. D1 leaves the neighbour prefetch putting
over-cap requests on the wire from a scroll in the refused state, and D2
loses that scroll when the refusal clears: the status line empties over a
cell still showing the previous image, and the next scroll skips one.
