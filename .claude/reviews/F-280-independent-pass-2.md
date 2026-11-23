# F-280 independent review, pass 2

Reviewer: Claude (independent, read-only). Subject: F-280 after eight more
GLM slices, base `5dfb59f6`, pass 1 tree `13cf8d3a`, final tree `f9595009`.
Authority: `.claude/plans/F-280-design.md` whole file, unchanged since the
base, its lead amendments winning. Every line number is on `f9595009`
unless named otherwise. GLM handoffs and the coordinator's
`results9.txt` and `auto.log` were read as evidence of what ran, not as
authority.

Method. Every pass 1 finding was re-read at its site and its repair read
against the plan sentence it answers. Every write to the four window fields
in page.html was listed and classified, then walked against the census pin.
The AC15 rule was read against every site in page.html that resets a tile
canvas or changes what a tile draws. Every gold the repairs moved was
recomputed by hand from PS3.3 C.11.2.1.2.1, C.11.2.1.3.2 and C.11.6.

The entry point, the census and most repairs are right. Two defects remain:
the AC15 skip leaves tiles blank after any fault, and the AC11 control never
holds the request its row is about, so it cannot go red against the defect
it names.

## Defects

### D1. The AC15 skip suppresses the repaint after a fault, so tiles stay blank

`page.html:6991` to `6993` skips a tile whose `node.paintedKey` equals the
key it would paint. The comment at `6988` to `6990` says a tile whose DOM
was reset carries no paintedKey. That is false for `showFault`
(`page.html:7640` to `7658`), which sets every tile canvas to
`node.width = 1; node.height = 1;` at `7654` to `7657` and leaves
`paintedKey` and `paintedImage` as they were. Slice 8's handoff says "a DOM
reset clears paintedKey on both reset paths", and it counts only the two
resets inside `paintTiles` (`7006`, `7079`).

The drawn state then differs from the key. In tile mode, `showIndex` onto an
undrawable image calls `showFault` (`5940`). Tile mode stays on, because
`gridAllowed` checks only file size. Scroll back and `paintTiles` finds each
node's old key equal to the new one and `continue`s. The tiles that showed
images k, k+2 and k+3 stay 1 by 1, so `sizeTile` gives 0px, and their labels
still name a window. The pump's own fault (`6040`, a non-FileChanged
`/preview` failure in tile mode), the video fault (`1767`) and the waveform
faults (`5779`, `5843`) reach the same reset. After a single failed preview
on the current image, every later draw of that tile set stays blank until the
key changes. No suite runs tile mode across a fault, so the gate is green.

Correct content: clear `node.paintedKey = null` (and `node.paintedImage =
null`) inside `showFault`'s canvas loop at `7654`, and keep the comment true.
Add a red-capable control. The kind fixture (`window.mjs` `writeKindFolder`,
series #2: mono, RGB-Spp1, mono) does it in Four images. Press Shift+G,
ArrowDown onto the unreadable slice, ArrowUp, then assert every painted tile
is back at width 32 with its gold greys. On `f9595009` that control goes red
on the first tile.

### D2. AC11 never holds a frame-list request, so it cannot go red against N6

The row's wrong implementation is "the unguarded `paintTiles` at 4888", now
the `!seriesWindowWanted` term at `page.html:8204`. Exercising it needs a
`/inspect` reply that lands while the series window is still wanted.
`auto.mjs:1675` presses ArrowDown once. In `writeFrameSeries`
(`auto.mjs:1575`) the images are plain (instance 1), then frames 0 and 1 of
the multiframe (instance 2). One ArrowDown reaches frame 0, and
`refreshFrameWindows` returns for `image.frame === 0` (`page.html:8171`).
The wait at `1676` (`windowsPerFrame === true`) passes on frame 0 too.
`refreshFrameWindows` has only two callers (`5904` for the current image and
`7020` inside a tile paint), and neither runs for frame 1 while the series
window is held. So `releaseInspect()` at `1686` releases nothing, and
`heldCounts` is zero whether or not the guard exists.

The coordinator's `auto.log` line 17 confirms this. Tile 2's first settled
paint has key `filedefault`, so frame 1's list was still unknown after the
held phase. It would have been known if its `/inspect` had been asked and
then released at `1686`. Slice 9's own comment (`auto.mjs` problems function,
tile 2) says the list "is first asked at the settled paint". Delete `8204`'s
guard and AC11 stays green. The plan's AC11 row says RED on the old source.

Correct content, per D7's sequence ("ArrowDown to multiframe frame 1 with
`/inspect` held"): press ArrowDown twice to reach `images[2]`, and wait
Node-side until the `/inspect` route holds a request. Press ArrowUp twice,
press Shift+G, release `/inspect`, then wait on the terminal event
`seriesOf(activeViewport()).images[2].frameWindows !== null`, never a sleep,
and assert zero tile paints. Then release `/series-window` and assert each
tile paints once, with tile 2's single paint at key `file0` naming `F1ONLY`.
The tile-2-twice clause then goes away, because the list is known before the
settled paint. Also assert the inspect hold caught at least one request, so
the control cannot pass vacuously again.

## Smells

### S1. The N2 repair is dead code

`page.html:3464` reads `if (!chooseWindow(vp, { override: ... }, { gesture })) return;`.
`chooseWindow` is `async` (`8032`), so it returns a Promise, which is always
truthy, and the early return never runs. A refused remote window still moves
`gesture.x`, `gesture.y` and `gesture.choice` (`3473`). The comment at `3461`
to `3463` claims the base's behaviour, and the code does not have it.
Correct content: call `remoteChooseWindow` directly on this arm, which is
synchronous and already reached through `chooseWindow`'s second line.
`if (!remoteChooseWindow(vp, { override: ... }, { gesture })) return;` keeps
the fold, because the remote arm of the entry point is exactly that call.

### S2. AC13 and AC7 claim GREEN on the old source, and slice 5 showed RED

`window.mjs:1772` to `1779` says AC13 is "GREEN on the old source and after".
`preferences.mjs:1335` says the same of AC7. Slice 5 moved the page, because
both were red on the pre-slice-5 tree. On that tree the trial fetched under
`vp.mainAbort.signal`, and every `showIndex` aborts that signal (`5865`).
The invert press (AC13) and the reader's commit (AC7) dropped the held trial
as an `AbortError`. That is also the base's shape, so both rows are RED on
the old source and GREEN after. The plan's D8, AC13 row and AC7 row make the
same claim. N5 requires the per-row RED and GREEN statement to be true.
Correct content: both comments state RED on the old source, naming the pump
signal's abort as the mechanism, and the plan's AC13, AC7 and D8 text is
amended to match (S3).

### S3. The plan owes an amendment for what the slices decided

The plan file is byte-identical to the base. Since pass 1 the page gained
two mechanisms the plan does not state.

- `page.html:8066` to `8074`, the trial's own `AbortController`, which is
  never aborted. Every trial now runs to completion. That covers a trial
  superseded by a newer choice and one orphaned by `loadSeries`,
  `resetViewports`, `remotePrepareActivation`'s `mainAbort.abort()` (`2185`)
  or a hidden cell. Each still posts its file and holds its `inflight` entry.
  `still()` keeps the commit right, so no pixel is wrong, but the
  cancellation those callers relied on is gone and the plan says nothing
  about it.
- `page.html:6973` to `6993`, the AC15 rule and the per-node `paintedKey`
  invariant. The comment states the rule and the changed-file exception
  well. It does not say this is the coordinator's OQ4 (a) ruling as amended
  in slice 8, and it does not list the canvas reset sites the invariant
  depends on, which is how D1 happened. On "smallest": the double paint is a
  pair of triggers (the pump's paint after the wait at `6004` and the
  `showIndex` or frame-list repaint at `5949` and `8204`). A memo inside
  `paintTiles` instead covers every caller, and its invariant has to be
  re-established at every canvas reset. It is the widest correct-looking
  rule, not the smallest.

The plan also does not record AC16's inserted Reset (slice 6), AC11's
tile-2 count (slice 9, which D2 removes), or the `remotePrepareActivation`
row in D9's list (pass 1 S6, now in the LLD and the census). Correct
content: a lead amendment section recording each, with the AC15 comment
naming the amendment and its reset-site list.

### S4. Controls that decide on a fixed sleep, not a terminal event

Plan Approach item 12 says no fixed waits. Several assertions depend on
sleeps. At `auto.mjs:1687`, 800 ms decides AC11's zero-paint assertion
(after D2's fix the terminal event is `frameWindows` set). At
`window.mjs:1623` and `1629`, 800 ms and 400 ms in AC6's aborted half stand
between the source's commit and the `unroute`. At `window-link.mjs:1588`,
400 ms in the D9 replacement case stands between ArrowDown and the release
(the terminal event is the source's `currentImage` on WL-R1 and
`!mainBusy`). At `auto.mjs:1831`, 800 ms precedes AC15's count. The settle
before a negative count may stay. The waits that gate a release or an
unroute should be the page's own state.

### S5. The D7 repair has no control, and the tile-mode video branch still drops

`page.html:8114` takes `showIndex` when the stack moved, which repairs pass 1
D7 for a single video view, but no control exercises it, so it is not shown
red-capable. The tile branch still goes through `publishVideoGrid`, whose
`current()` (`6951` to `6953`) requires `index === vp.viewIndex` and
`image === currentImage(vp)`. So a video choice held across an image move in
Four images is dropped, not committed as D1 rules. The state stays
consistent, so nothing is quietly wrong, but the departure is undeclared.
Correct content: a line under "What the specification does not cover" for
the tile-mode video residual. Add a control for the single-view arm if the
library or video fixtures allow, or else state its absence in the AC table.

## Nits

- N1. `page.html:3539` and `docs/lld/viewport.md:175` say the batch's
  `windowChoice` is "captured at commit". It is captured at queue time in
  `remoteQueueBatch` (`3550`), and the commit is the send in
  `remoteFlushBatch`. Write "captured at queue time".
- N2. `page.html:3600`'s epoch term also gates `ecg-view` and `resize`
  batches, which carry no window. A dropped resize leaves
  `geometryPending` unfinished, and a later identical resize returns early
  (`2992` to `2993`). No window choice reaches a waveform owner today, so it
  is unreachable. Worth one comment line.
- N3. `bin/ocelli.sh:70`'s parenthetical names no F-280, though
  `worker.mjs` is F-280's suite. The registration at `353`, after
  `remote-display.mjs` and before `launcher.mjs`, is right, and so is the
  suite name in the description.
- N4. `colour.mjs:572` waits for `overrideWindow === null && !mainBusy`,
  which already holds before Reset is clicked. The control's final
  assertion is still red-capable (a committed region override fails it),
  but the wait proves nothing about Reset's commit. Wait on the
  `windowChoice` passing the value captured before Reset.
- N5. `window-link.mjs` `record-not-drawn` fails only when
  `call.next.override` exists with the wrong `fn`. A copy that sent an index
  or a preset passes this block, though other blocks catch it. Require
  `isManualOverride(call.next, 40, 400, "LINEAR_EXACT")` here as the sibling
  blocks do.

## The five questions

1. **Pass 1 findings.**
   - D1: repaired. `w` is pressed before the first drag in all six controls.
   - D2: repaired and recomputed. The first drag from 40/400 at speed 2 gives
     80/460. The second starts at speed 2.3, giving centre 80 + 40 x 2.3 = 172
     and width 460 + 50 x 2.3 = 575. With c' 171.5 and w' 574,
     ((40 - 171.5) / 574 + 0.5) x 255 = 69.081, so the grey is 69. HU -800 is
     below -115.5 and clamps to 0. The 80/460 gold is
     ((40 - 79.5) / 459 + 0.5) x 255 = 105.556, grey 106. AC10's single drag
     keeps 120/500 and 87.
   - D3: repaired. The preset shape is used for the tuple, `activePreset`,
     `Lung` and `Bone`.
   - D4: repaired. The hold's route record plus the reader's commit
     `activePreset === "bone"`.
   - D5: repaired and recomputed. The warm-up gives 178.5/318.75. Choice A
     gives 178.5 - 30 x 1.59375 = 130.6875 and 318.75 - 40 x 1.59375 = 255.
     Choice B gives 130.6875 + 10 x 1.275 = 143.4375 and 255 + 20 x 1.275 =
     280.5. Under LINEAR_EXACT the lower bound is 3.1875, so stored 0 draws 0.
     The others draw 55.28, 113.47 and 228.92, so the bytes are
     [0, 55, 113, 229]. The coordinator's run printed those bytes.
   - D6: repaired (`auto.mjs` wants 2).
   - D7: repaired, with S5.
   - S1: repaired as ruled. The flush compares the captured `windowChoice`,
     and dropping `owner.choice` there is behaviour-neutral. Every
     `owner.choice` move replaces or clears `pair.batch` (`2690`, `2933`,
     `2985`, `2994`, `3139`, `3158`, `3546`) or cancels the owner.
   - S2: repaired, red-capable by re-installing the stale batch. Without the
     term, A dispatches, `remoteWindow` moves, and `dispatched` includes
     `epochA`.
   - S3: repaired (per-body counts).
   - S4: repaired (`options.owner`).
   - S5: repaired (the origin is read and passed through `Number`).
   - S6: repaired in both LLDs.
   - N1 and N3: repaired. N2: dead (S1). N4: repaired. N5: handoff-only.
   - AC13's 172 and 255 recomputed: Bone y = 83.356 and 0.000, inverted
     171.644 and 255, giving greys 172 and 255.
2. **The entry point and the census.** These are every write on
   `f9595009`, with no other form found. `Object.assign` writes only at
   `7693`, and no object literal reaches `vp`.
   - Commit block: `8100` to `8103`. Declared resets: `loadSeries` `5238`
     to `5241`, `showIndex` `5885` to `5888` and `5903`, `resetView` `7829`
     and `7841` to `7843`.
   - Draft writes: `2196`, `8669`, `8755`, `12002` and `12067`, plus
     `resetViewports`' `Object.assign` at `7693`, pinned separately.
   - Undeclared writes: none.

   The totals are override 4, draft 9, preset 5 and index 4. `preview.rs`'s
   per-body table sums to exactly these, and the page-total check matches.
   `copyWindow` (`12364` to `12400`) and `remoteChooseWindow` write no field.
   The census pin counts exactly the classification.
3. **The AC15 rule.** It does not suppress a paint whose drawn state differs
   for an invert or window change (the key moves), a refusal or FileChanged
   (both catch arms clear the key), a changed or closed file (the slice 8
   terms), a remote frame or a waveform (`paintTiles` returns at entry and
   the canvases are untouched), or a cache drop (the canvas keeps its
   pixels). It does suppress the repaint after a fault, which is D1. It is
   not the smallest rule (S3). The comment states the rule and not the
   amendment (S3).
4. **Controls.**
   - Golds derive from the plan and the fixture bytes, except where noted.
   - Each problem function names its wrong implementation.
   - Red-capable: AC4, AC5, AC6, AC9, AC12, AC16, AC17, AC19 and AC20, plus
     the kind arms.
   - AC11 is not red-capable (D2).
   - AC13 and AC7 misstate their old-source result (S2).
   - Sleeps sit where a terminal event exists (S4).
   - Side moved, against each cited plan sentence:
     - Slice 4: AC5 and AC12 wait on the page's real refusal sentence, which
       the plan does not spell out. Accepted.
     - Slice 5: the page moved for AC13 and AC7. Accepted, but see S2 and S3.
     - Slice 6: AC16 gained a Reset so the drag arm starts "from the settled
       file window". Accepted. The fixture slope fix was right, since an
       unusable DS refuses.
     - Slice 7: the colour origin is passed through `Number`, AC20 filters on
       the target, and the sentence is read with the pointer off the menu.
       Accepted.
     - Slice 8: the skip is narrowed to open and unmarked files. Right as far
       as it goes (D1).
     - Slice 9: tile 2 at a new key is not a double paint. True, but it
       exists only because of D2.
   - The coordinator's `histogram.mjs:1384` wait is right. `overrideWindow`
     is null after the preset draw and is set only by the routed commit,
     which is plan S3's declared transient.
5. **Registration and documents.** `worker.mjs` runs after
   `remote-display.mjs` and before `launcher.mjs` with `F202_VIEWER_BINARY`,
   as F-202 requires, and the GATES list carries it (N3 for the F-ID). The
   README sentence matches the tree. `series-open.md` is right.
   `viewport.md` is right except N1, and it is silent on the tile rule and
   the trial's own abort controller (S3).

## Readiness

`f9595009` is not ready to compose onto the sprint composition. D1 is a
user-visible regression this story introduced: blank tiles after any fault
in Four images. D2 leaves the folded N6 finding without a control that can
fail. Both repairs are small: one line in `showFault` plus a control, and
two key presses, a held-request check and a terminal wait in AC11. A pass 3
over those two, S1 and the S2 and S3 text is enough.

2D/5S/5N
