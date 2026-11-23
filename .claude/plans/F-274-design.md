# F-274, Window link sends the numeric window

**Status**: approved
**Epic ref**: E38.65
**Sprint**: S48
**Estimate**: 2w

The 2w figure is the allocation's provisional lead suggestion, not measured
effort and not capacity-approved.

## Lead amendment after design round 1

The independent review found 4 defects, 8 smells and 6 nitpicks, confirmed
over 20 claims and confirmed the cornerstone 5.8.2 behaviour quoted below.
The lead ruled, and this revision is written to the rulings. Each ruling
names where it landed. The design round 2, 3 and 4 amendments revise
items of earlier rounds and say so where they do.

- **D1, the refuse rule must not skip colour.** `fileWindowNumbers` returns
  null for a colour source, so after Reset in a colour source the linked
  colour target kept the copied drag override and `colour.mjs`'s
  `linkedWindows` went red. A colour source in the file state now copies the
  state as today, `overrideWindow` null, `activePreset` null and
  `windowIndex` 0. Landed in Scope, the state table, AC8 and AC11, and as a
  mutation control.
- **D2, delete `shownFunction`.** `shownWindow` is stale at Reset, and its
  fallback gives LINEAR for an auto image. `fileWindowNumbers` returns the
  function from the record like the pair. Landed in Scope, AC6, AC9, AC16
  and the mutation list. Round 2's S2 moves where the record's function
  lives, see the round 2 amendment's S2.
- **D3, AC3's row and pairs.** The source gets two stored pairs, the row is
  selected by kind and index, and the wrong implementation's pair is written
  out as centre 30, width 80. Landed in the reproducer, the fixture list and
  AC3.
- **D4, AC12's pins.** `seriesWindows.get(image.seriesKey)` is pinned inside
  `fileWindowNumbers` and `fileWindowNumbers(image, source)` inside
  `copyWindow`. The existing pin at `tests/preview.rs` line 9437 stays true
  and only its comment and error text are rewritten. Landed in AC12.
- **Open question 1, closed as (a).** The story says "instead of the index",
  and the file state copy is numeric on Reset, a file row and the auto row,
  with the pinned assertions rewritten in this story. Recorded under Open
  questions with the lead's answer.
- **Open question 2, closed as (a) with D1's colour fix.** A record that
  names no pair sends nothing, except a colour source in the file state,
  which copies the state. Recorded under Open questions.
- **S2, invert travels.** REVERSED by the round 2 ruling D4. The floor for this page
  never syncs invert: StackViewport's `setInvertColorCPU` and
  `setInvertColorGPU` (1028 to 1060) fire no event and `setVOIGPU`'s detail
  (1162 to 1167) carries no invert, so the synchronizer's
  `syncInvertState` arm cannot fire for a stack target. The invert write
  and AC15 are dropped.
- **S3, the function departure stated plainly.** Restated by the round 2
  ruling S1, which names the range translation the floor performs and the
  two remaining departures. Landed in Deviations.
- **S1, cross-kind and unusual targets.** State rows and one AC for an MR
  target linked to a CT source, a target with a VOI LUT Sequence and a
  per-frame target. Landed in the state table and AC14, with the VOI LUT
  Sequence target also exercised by AC7's first step.
- **S4, a refused Reset.** The target keeps whatever window an earlier copy
  gave it. Landed in the state table and the `copyWindow` comment.
- **S5, AC2 asserts the reply.** AC2 waits for the reply and asserts its
  window headers, not only the corner.
- **S6, the sentence assertion is named.** AC13 names the assertion in
  `the_page_links_viewports` and the writes list carries the file.
- **S7, the series text travels unchanged.** Landed in `fileWindowNumbers`
  and AC6.
- **Nitpicks.** The WindowLevelTool call is at lines 94 to 96, the
  BaseVolumeViewport return at 528, and StackViewport's `setVOIGPU` event at
  1162 is now quoted. The F-209 quote is cited to line 496. The line 493 pin
  is attributed. The README quote is marked as one paragraph with its gap.
  AC10 states that B becomes the source and asserts A's resulting state.

## Lead amendment after design round 2

The independent confirmation found 4 defects, 3 smells and 8 nitpicks. It
confirmed every round 1 ruling, the `voiSyncCallback` transcription, that a
CT pair on an MR target matches the floor, the VOI LUT Sequence target, that
no 0.5 offset can creep in, the numbers of AC1, AC2, AC3, AC6, AC9, AC10,
AC11, AC14 and AC16, the page contract pins, registration, tiers, prose, and
that F-279's change is compatible. The lead ruled, and this revision is
written to the rulings.

- **D1, the drawn-function mutation is not caught without dropping the
  cache.** `resetView` calls `showIndex` before `copyWindow` (page.html
  4653 to 4654), and a cache hit paints synchronously through `applyGrey`
  (3110 to 3115, `shownWindow` written at 3190), so by the time the copy
  reads what was drawn it already equals the record. AC16 and AC10 now call
  `await page.evaluate(() => dropCache())` immediately before Reset, as
  `colour.mjs` line 310 does, and assert that the source's own file-state
  `/preview` request is seen after Reset. With no cache the source's repaint
  is in flight when the copy runs, so a copy that reads the drawn window
  sends the previous state's function and goes red. Landed in AC10, AC16 and
  the mutation list. Not in AC6, where the record and the drawn function
  agree in every state the case reaches.
- **D2, auto.mjs's linked Reset assertion goes red under Open question 1
  option (a).** `observeLinked` settles the other cell on `Auto window`
  after Shift+R and `linkedProblems` wants the target's own series window
  (auto.mjs 732 to 765 and 827 to 835), and the header comment at 26 to 27
  states the old rule. auto.mjs joins Scope, Writes and Open question 1's
  affected list. `observeLinked` settles on `manual` and asserts
  `after.line === "WW " + source.width + "  WL " + source.center + "  manual"`,
  the header comment is rewritten, and AC18 pins it. Amended by the round 3
  ruling D2: `source` is read before Shift+R as the series entry object and
  the settle is the full expected line, see AC18. Landed in Scope,
  Writes, AC18 and Open question 1.
- **D3, the per-frame function cannot come from the top level.** The scan's
  `windowFunction` is the top-level attribute alone (preview.rs 3598 to
  3603), so the round 2 `frame != 0` branch refused every per-frame source
  with no top-level `(0028,1056)`. The branch and the `refreshFrameWindows`
  field are deleted, and the "function not held" state row with them. The
  function comes from S2 instead. A new AC has fixture P as the source on
  frame 1. Landed in Scope, `fileWindowNumbers`, the state table and AC17.
- **D4, the floor never syncs invert on this page.** Correcting round 1's
  S2. `invertStateChanged` exists only in BaseVolumeViewport.js. Stack
  viewports are what every page cell is, and the oracle's own page opens
  `ViewportType.STACK` (tools/oracle/page/app.mjs 284). StackViewport's
  `setInvertColorCPU` and `setInvertColorGPU` (1028 to 1060) fire no event,
  and `setVOIGPU`'s event detail (1162 to 1167) carries no invert, so the
  synchronizer's `syncInvertState` arm never fires for a stack target. The
  floor for this page never syncs invert. The invert write and AC15 are
  dropped, the round 1 S2 bullet as rewritten by this ruling and item 6
  quote StackViewport, and a target the
  user inverted keeps its invert. Landed in the Normative source, What the
  specification does not cover item 6, Scope, `copyWindow`, the consumer
  map, the state table and the mutation list.
- **S1, the departure restated.** For LINEAR and LINEAR_EXACT, sending the
  source's centre, width and function is the faithful translation of the
  floor's GPU range: the floor derives the range through the source's
  function and the target applies that range (StackViewport GPU
  `transferFunction.setRange` at 1153). Worked example: a LINEAR_EXACT
  source at 40 over 400 sends the range -160 to 240, and a LINEAR target
  draws 127.5 at the centre. Against the GPU path the only departures are a
  SIGMOID target of a non-SIGMOID source and a SIGMOID source into a non-SIGMOID target, with AC9 as the control. Recomputed
  by the round 4 ruling DF1: against CPU targets without a VOI LUT Sequence the
  departure is a SIGMOID source, because the CPU fallback implements only
  the linear LUT and draws the received range linearly, for targets without a VOI LUT Sequence. A CPU target carrying a VOI LUT
  Sequence keeps that LUT. Ocelli applies the copied pair on that target. Landed in Deviations.
- **S2, the frame-resolved function field.** Option (b). preview.rs writes a
  frame-resolved VOI function into the window rows of the scan and
  `/inspect` JSON, built from `voi_function` (preview.rs 2279 to 2286), and
  the copy reads the source's function from the row for every frame, so an
  Enhanced multiframe whose `(0028,1056)` lives only in the Frame VOI LUT
  Sequence copies its real function and not LINEAR. preview.rs and its tests
  join the write set, and AC17 uses it. preview.rs's concurrent writers are
  named in Dependencies. Landed in Scope, `fileWindowNumbers`, the consumer
  map, Dependencies, AC17 and the mutation list.
- **S3, the census and F-279.** F-279 and F-265 join the page.html census,
  F-280's plan now exists and joins it, and Dependencies names F-279 as
  building after F-274 with its one-line `from` edit at the override branch.
  F-273's plan is never opened and excluded from every search. Landed in
  Dependencies.
- **Nitpicks.** N1 the corner lines are given in full, including B's own
  line from its fixture. N2 the non-CT clause is deleted from AC3. N3 AC5
  names the layout and cells. N4 the mutation says "restore today's
  copyWindow body". N5 AC11 names only 345 to 348 as changed. N6 the
  synchronizer quote cites 2 to 18 and includes the colormap block. N7 the
  README quote drops "elided where marked". N8 the units paragraph says the
  pair and function travel verbatim. Each landed at its site.

## Lead amendment after design round 3

The independent confirmation of round 3 found 2 defects, 3 smells and 5
nitpicks. It confirmed every round 2 ruling applied, the S2 row field is
frame-resolved through `frame_fields` (preview.rs 3442) and `window_rows`
and survives into `refreshFrameWindows` (page.html 4857 to 4881, the rows
stored at 4872), `push_window_rows` is the only emitter of the rows JSON
(one call site, preview.rs 3473), the round 2 ruling D1's `dropCache`
forces the miss so AC10 and AC16 go red under the mutation with F-274
before F-280, the round 2 rulings D3 and D4, fixture P on frame 1, every
recomputed number, AC7, AC11, every cited line and pin, the tiers, the
write set and the prose.
The lead ruled, and this revision is written to the rulings. Each ruling
names where it landed.

- **D1, the order is F-274, then F-279, then F-280.** F-280's own plan
  recommends the opposite (F-280 plan line 231), and this ruling replaces
  that recommendation. F-280 is being told that folding `copyWindow` into
  `chooseWindow` means re-deriving this story's AC10 and AC16
  discriminating mechanism, the dropped cache and the source's own
  file-state request after Reset, and AC12's `resetView` pin, because its
  entry point removes the `copyWindow(vp)` call from `resetView` (F-280
  approach item 4). Landed in Dependencies, the order paragraph rewritten.
- **D2, `observeLinked` settles the full line.** Amending the round 2
  ruling D2. In `observeLinked`, compute `source` before pressing
  Shift+R, as the series entry object `{ center, width }` (today it is a
  string ending in `Auto window`, auto.mjs 759 to 762). Then settle on the
  full expected line, `settle(page, { prefix: "WW " + source.width +
  "  WL " + source.center + "  manual" }, other)`, or wait until the line
  differs from `dragged.line`, then assert equality in `linkedProblems`.
  A settle on the suffix `  manual` alone returns at once, because the
  cell already ends that way after the drag (`settle` at auto.mjs 462 to
  471, the drag's own settle at 749). `linkedProblems` compares the pairs
  now that `source` is an object, the round 4 ruling SM1. Landed in AC18
  and the round 2 ruling D2 bullet.
- **S1, the departure recomputed.** Correcting the round 2 ruling S1, and
  recomputed again by the round 4 ruling DF1. "Exactly two departures"
  holds against the floor's GPU path: a SIGMOID target of a non-SIGMOID source and a SIGMOID
  source into a non-SIGMOID target. Against the floor's CPU path the departure for targets without a VOI LUT Sequence is a SIGMOID
  source, because the CPU fallback implements only the linear LUT and
  draws the received range linearly only when the target has no VOI LUT Sequence: 127.5 at
  40 for a LINEAR_EXACT source at 40 over 400 and 127.820 for a LINEAR
  source. A CPU target carrying a VOI LUT Sequence keeps its LUT, while Ocelli draws the copied pair. The phrase "picks up a 0.5 offset" is
  dropped. Landed in the round 2 ruling S1 bullet, the Normative worked
  example and Deviations.
- **S2, the F-202 order sentence.** If F-202 lands first, `window_rows`
  calls the crate's `frame_voi_function` (F-202 plan line 1551) and the
  copy keeps F-202's skip of a viewport showing a remote frame (F-202
  plan line 2638). If F-274 lands first, F-202's call-site census (F-202
  plan line 1561) gains `window_rows`. Landed in Dependencies.
- **S3, the census corrected.** `page.html` gains F-247, whose write set
  names it (F-247 write set item 16) beside `src/preview.rs` (item 10),
  and F-249 names `src/preview.rs` in its local half, so the Rust
  concurrency set is F-202, F-247, F-249, F-250, F-265 and F-277. None of
  the plans in the set touches `window_rows` or `push_window_rows`.
  F-273's plan is never opened and is excluded from every grep. Landed in
  Dependencies.
- **N1, what the row `fn` field emits.** No `(0028,1056)` anywhere gives
  `"LINEAR"`, because `voi_function`'s `None` is `VoiFunction::Linear`
  (preview.rs 2281), matching `file_window_of`. A top-level value gives
  its name only through `TopLevelFallback::Allowed` (preview.rs 2235 to
  2236). Any `Err` from `voi_function`, an unknown name or a non-text
  value, gives `""` and must not take the `.ok()?` path that empties the
  list (the existing slot reads at preview.rs 3851 to 3854). The updated
  test strings are named in Tests: 7765 in `enhanced_frames` gains
  `"fn":"LINEAR_EXACT"`, the `row` helper and 8166 and 8203 gain
  `"fn":"LINEAR"`, and one new row case carries an unknown function
  giving `""`. Landed in Scope and Tests.
- **Nitpicks.** N2 AC17 names its layout and target cell, and its
  wrong-implementation text now says `knownFunction("")` sends LINEAR,
  rewritten by the round 4 ruling SM2 to the sends-nothing return.
  N3 AC18 lives in auto.mjs, so the Approach step and the Tests browser
  row no longer list it under `window-link.mjs`. N4 one name per
  amendment round, applied to the round 3 references. N5 the override
  branch is at the override-copy branch of this plan. Each landed at its site.

## Lead amendment after design round 4

The independent confirmation of round 4 found 1 defect, 2 smells and 4
nitpicks. It confirmed round 3 D1 (the order), D2 (the settle really
waits for the copied paint), S2, S3 and N1, every pin and cite, AC7,
AC10, AC11, AC16 and AC17, the GPU figures, the tiers, the write set and
the prose. The lead ruled, and this revision is written to the rulings.
Each ruling names where it landed.

- **DF1, the CPU fallback departure recomputed a second time.**
  Correcting the round 3 ruling S1. cornerstone 5.8.2's CPU fallback
  implements only the linear LUT. `setVOICPU` (StackViewport.js 1061 to
  1092) converts the range with `toWindowLevel` and stores width and
  centre only, `getLut.js` calls `generateLut` with width, centre and
  voiLUT, and `getVOILut.js` 24 to 28 uses
  `generateLinearVOILUT` unless the viewport carries a voiLUT, the stored `voiLUTFunction`
  (`createViewport.js` 29, `computeAutoVoi.js` 13) never read by the CPU LUT build.
  `toWindowLevel`'s +1 cancels its `c - 0.5` and `w - 1`, so every CPU
  target without a VOI LUT Sequence draws the received range linearly: 127.5 at 40 for a
  LINEAR_EXACT source at 40 over 400 (range -160 to 240, 401 over 40.5)
  and 127.820 for a LINEAR source (range -160 to 239, 400 over 40).
  Against CPU targets without VOI LUT Sequence, the departure is a SIGMOID source. A sequence target keeps its LUT under the floor, while Ocelli uses the copied pair. Against
  the GPU path the two are a SIGMOID target of a non-SIGMOID source and a SIGMOID source into a non-SIGMOID target. The
  CPU path draws the range linearly only without a VOI LUT Sequence, and "the target then
  re-derives the range through its own function" is deleted. Every
  figure was re-verified against the pinned sources this round. Landed
  in the round 2 ruling S1 bullet, the round 3 ruling S1 bullet, the
  Normative worked example and Deviations.
- **SM1, the dead pair check in `linkedProblems`.** With `source` an
  object, `!seen.own || seen.own === seen.source` (auto.mjs 827 to 835)
  can never fire, because a string never equals an object. Decided:
  compare the pairs, `!seen.own || seen.own === "WW " +
  seen.source.width + "  WL " + seen.source.center + "  Auto window"`,
  keeping the non-empty own guard. Landed in AC18 and the round 3
  ruling D2 bullet.
- **SM2, an empty fn sends nothing, matching the floor.** In
  `fileWindowNumbers`, a row whose fn is "" (an unknown `(0028,1056)`,
  which the source itself refuses at draw, preview.rs 1320) sends
  nothing, `if (!entry.fn) return null`. cornerstone sends nothing there
  too: `toLowHighRange` throws at windowLevel.js 23. The step is added
  to the new row case rather than AC7, because AC7's D names no rows at
  all while this corner names a pair with an empty function, and no
  browser fixture carries an unknown function, so the new row case's
  page pin is the one check that rejects a copy that resolved the empty
  fn through `knownFunction`. Landed in item 8, the Scope code and the
  Tests contract row.
- **NP1, the cross-references name the heading round.** The round 1 S2
  bullet, item 6 and AC15 name the round 2 D4 that reversed S2, the
  rejected `windowFunction` alternative names the round 2 D3, item 2
  names the round 2 S2, the round 1 S3 bullet names the round 2 S1, the
  round 1 D2 bullet names the round 2 S2, and the round 1 introduction
  names the design round 2, 3 and 4 amendments.
- **NP2, the row-case fixture names.** 7765 is `enhanced_frames` and
  gains `"fn":"LINEAR_EXACT"` from its per-frame item, 8166 is
  `late_per_frame` and 8203 is `own_window_frames`, both with the row
  helper as `"fn":"LINEAR"`. Landed in the Tests contract row.
- **NP3, the dropped-fn mutation faults.** A dropped fn sends
  `X-Ocelli-Window-Function: undefined` (requestGrey, page.html 3641,
  one past the ruling's 3640) and `parse_function` (serve.rs 3819,
  defined at 3895) refuses it, so the target faults instead of drawing
  at LINEAR. With the fault mechanism the red set widens to the
  corner-observing rows as well. Landed in the mutation list.
- **NP4, the restore-body mutation lists every red AC.** Restoring
  today's `copyWindow` body turns AC1, AC2, AC3, AC6, AC7, AC9, AC10,
  AC11, AC12, AC14, AC16, AC17 and AC18 red and leaves AC4, AC5, AC8
  and AC13 green. Landed in the mutation list.

## Lead amendment after design round 5

The coordinator applies the recovered round-6 rulings: qualify CPU targets
by absence of a VOI LUT Sequence, distinguish the two mixed SIGMOID cases
from SIGMOID-to-SIGMOID, pin the empty-function skip in AC12, and record the
Reset-source divergence. Status remains draft pending independent review.

## Normative source, transcribed

### The story and its filing

`docs/sprints/BACKLOG.md` line 398:

> | F-274 | E38.65 | S48 | Window link sends the numeric window: a linked viewport receives the source viewport's window centre and width, as cornerstone3D 5.8.2's VOI synchronizer sends them, instead of the index of a window in the file, so linked series whose files carry different windows show the same values | TS | 2w | F-209, F-245 | pending |

`docs/sprints/allocation.json`, the F-274 row's notes, verbatim:

> Filed from the S46 whole-sprint review pass 1 smell S1. Cornerstone-floor rule: cornerstone3D 5.8.2 synchronizes VOI by its numeric range, the F-209 index copy is weaker than that, and every feature must be at least what 5.8.2 does. Changing F-209's documented design choice needs normal design approval. S47 already exceeds both packing caps, so the story is in S48. Estimate 2w is a provisional lead suggestion, not measured and not capacity-approved.

`.claude/reviews/S46-sprint-pass-1.md` line 27, the smell that filed it:

> **S1** Window link copies the file-window index rather than the numbers, weaker than cornerstone3D 5.8.2's numeric VOI sync. A documented F-209 design choice, so changing it is a design decision. Carried as a follow-up for S47 planning under the cornerstone-floor rule.

The documented design choice being changed, `.claude/plans/F-209-design.md`
line 496:

> **A copy sets the target record and redraws it.** `/preview` takes the window as headers from `view.overrideWindow`, `view.activePreset` and `view.invert`, so a copy sets the target's `overrideWindow` (a copy of the object) or `activePreset`, clears its `draftWindow`, and calls `showIndex(target, target.viewIndex)`. It never calls `applyPreset` or `resetView` on a target, because both clear more than a window. Reset copies the file window, `overrideWindow` and `activePreset` both null. Invert, rotation, flips and pan are never copied.

And the hover sentence the page carries today,
`examples/folder-viewer/src/page.html` line 1099:

> "A window set in the outlined viewport is copied to the others when the drag ends, and on a window row, a region window or Reset. A preset is not sent to an image the local process does not offer it on, a file window past an image's own list shows that image's first usable window, and windows are copied only between images of the same kind, monochrome or colour."

And the README sentences, `README.md` lines 370 to 379. This is one
paragraph, quoted here from "Window copies" to the end of the window
sentences, and the Zoom sentence that continues the same paragraph on line
377 is not part of this story:

> Window copies the source's window when a W/L drag ends, on a window row, on a region window and on Reset. A preset is not sent to a viewport whose image the local process does not offer it on, which is any image that is not CT. A file window is sent by its place in the list, and a viewport whose image lists fewer windows shows its first usable one. A window is copied only between images of the same kind, colour to colour or monochrome to monochrome. Reset is copied as Reset, so a monochrome viewport whose image stores no window returns to its own series' automatic window.

### cornerstone3D 5.8.2, quoted

Read from the pinned packages in the canonical checkout at
`tools/oracle/node_modules`, because this worktree has no `node_modules`.
Both `@cornerstonejs/tools` and `@cornerstonejs/core` resolve to 5.8.2 in
`tools/oracle/package-lock.json`, so the sources are the pinned ones.

The synchronizer sends `range`, the numeric object, and never an index.
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/synchronizers/callbacks/voiSyncCallback.js`
lines 2 to 18:

```js
export default function voiSyncCallback(synchronizerInstance, sourceViewport, targetViewport, modifiedEvent, options) {
    const eventDetail = modifiedEvent.detail;
    const { volumeId, range, invertStateChanged, invert, colormap } = eventDetail;
    const renderingEngine = getRenderingEngine(targetViewport.renderingEngineId);
    if (!renderingEngine) {
        throw new Error(`Rendering Engine does not exist: ${targetViewport.renderingEngineId}`);
    }
    const tViewport = renderingEngine.getViewport(targetViewport.viewportId);
    const tProperties = {
        voiRange: range,
    };
    if (options?.syncInvertState && invertStateChanged) {
        tProperties.invert = invert;
    }
    if (options?.syncColormap && colormap) {
        tProperties.colormap = colormap;
    }
```

The callback sends the range only. It does not forward `VOILUTFunction`, so
on the GPU path the target keeps its own function. It checks no modality and no rescale. It
copies invert and colormap by default, each behind its own option and, for
invert, behind the source's own `invertStateChanged` flag.

The event name and the option defaults,
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/synchronizers/synchronizers/createVOISynchronizer.js`
lines 4 to 14:

```js
export default function createVOISynchronizer(synchronizerName, options) {
    options = Object.assign({ syncInvertState: true, syncColormap: true }, options);
    const VOISynchronizer = createSynchronizer(synchronizerName, Enums.Events.VOI_MODIFIED, voiSyncCallback, {
```

The event detail carries the range as two numbers,
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/BaseVolumeViewport.js`
`getVOIModifiedEventDetail`, the return at lines 528 to 538:

```js
        return {
            viewportId: this.id,
            range: {
                lower: range[0],
                upper: range[1],
            },
            volumeId: applicableVolumeActorInfo.volumeId,
            VOILUTFunction: VOILUTFunction,
            colormap: matchedColormap,
            invert,
        };
```

`invertStateChanged: true` is added only by `setInvert`, at lines 509 to
513 of the same file. A plain window change reports no invert change, so a
drag copy under the floor does not write invert. An invert change does.

**This is the volume viewport alone.** A search of the pinned
`@cornerstonejs/core` dist finds `invertStateChanged` in
`BaseVolumeViewport.js` and the `EventTypes.d.ts` declaration and nowhere
else. A StackViewport never sets it:

`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/StackViewport.js`,
`setInvertColorCPU` and `setInvertColorGPU`, lines 1028 to 1060, quoted in
full because the absence is the point. Neither body contains a
`triggerEvent` call:

```js
    setInvertColorCPU(invert) {
        const { viewport } = this._cpuFallbackEnabledElement;
        if (!viewport) {
            return;
        }
        viewport.invert = invert;
        this.invert = invert;
    }
    setInvertColorGPU(invert) {
        const defaultActor = this.getDefaultActor();
        if (!defaultActor) {
            return;
        }
        if (!isImageActor(defaultActor)) {
            return;
        }
        if (actorIsA(defaultActor, 'vtkVolume')) {
            const volumeActor = defaultActor.actor;
            const tfunc = volumeActor.getProperty().getRGBTransferFunction(0);
            if ((!this.invert && invert) || (this.invert && !invert)) {
                invertRgbTransferFunction(tfunc);
            }
            this.invert = invert;
        }
        else if (actorIsA(defaultActor, 'vtkImageSlice')) {
            const imageSliceActor = defaultActor.actor;
            const tfunc = imageSliceActor.getProperty().getRGBTransferFunction(0);
            if ((!this.invert && invert) || (this.invert && !invert)) {
                invertRgbTransferFunction(tfunc);
            }
            this.invert = invert;
        }
    }
```

`setVOI` dispatches to the CPU and GPU paths at lines 411 to 412. The CPU
path's event detail, lines 1093 to 1098, carries the range alone:

```js
        const eventDetail = {
            viewportId: this.id,
            range: voiRange,
        };
        if (!suppressEvents) {
            triggerEvent(this.element, Events.VOI_MODIFIED, eventDetail);
        }
```

The GPU path's event detail, lines 1162 to 1167, adds `VOILUTFunction` and
still carries no invert:

```js
        const eventDetail = {
            viewportId: this.id,
            range: voiRangeToUse,
            VOILUTFunction: this.VOILUTFunction,
        };
        triggerEvent(this.element, Events.VOI_MODIFIED, eventDetail);
```

So for the stack viewports every page cell is, the synchronizer's invert
arm cannot fire: the source never reports `invertStateChanged`, and the
event the target receives carries no invert to copy. The floor for this
page never syncs invert. A target the user inverted keeps its invert.

Reset is a VOI change too, and fires the same numeric event.
`StackViewport.js` `_resetProperties`, lines 738 to 746:

```js
    _resetProperties() {
        let voiRange;
        if (this._isCurrentImagePTPrescaled()) {
            voiRange = this._getDefaultPTPrescaledVOIRange();
        }
        else {
            voiRange = this._getVOIRangeForCurrentImage();
        }
        this.setVOI(voiRange);
```

A W/L drag commits a numeric range,
`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/WindowLevelTool.js`
lines 94 to 96, applied through the helper at lines 224 to 229:

```js
        setViewportVOIProperties(viewport, {
            voiRange: newRange,
        });
```

```js
function setViewportVOIProperties(viewport, props) {
    const legacyViewport = viewport;
    if (typeof legacyViewport.setProperties === 'function') {
        legacyViewport.setProperties(props);
        return;
    }
```

So in 5.8.2 every VOI synchronizer delivery, drag, preset and reset alike,
carries the source viewport's numeric range at the moment of the change,
and the target's `setProperties({ voiRange })` applies those numbers. The
synchronizer does not copy `VOILUTFunction` from the event detail.

One more floor fact matters for the function this story sends. The range
endpoints are derived through the source's function,
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/windowLevel.js`
lines 8 to 21:

```js
function toLowHighRange(windowWidth, windowCenter, voiLUTFunction = VOILUTFunctionType.LINEAR) {
    if (voiLUTFunction === VOILUTFunctionType.LINEAR ||
        voiLUTFunction === VOILUTFunctionType.SAMPLED_SIGMOID) {
        return {
            lower: windowCenter - 0.5 - (windowWidth - 1) / 2,
            upper: windowCenter - 0.5 + (windowWidth - 1) / 2,
        };
    }
    else if (voiLUTFunction === VOILUTFunctionType.LINEAR_EXACT) {
        return {
            lower: windowCenter - windowWidth / 2,
            upper: windowCenter + windowWidth / 2,
        };
    }
```

and the target's GPU path applies that range as given,
`StackViewport.js` `setVOIGPU`, line 1153, inside the `!isSigmoidTFun`
guard at 1152:

```js
            transferFunction.setRange(voiRangeToUse.lower, voiRangeToUse.upper);
```

Worked through: a LINEAR_EXACT source at centre 40 width 400 sends the
range -160 to 240, and a LINEAR target draws `(40 - (-160)) / 400 * 255 =
127.5` at the centre. The floor's CPU path draws the received range
linearly too. `setVOICPU` (StackViewport.js 1061 to 1092) converts the
range with `toWindowLevel`, called at its line 1081 and defined at line 3
of `windowLevel.js`, which adds one to the width and one to the summed
centre, so -160 to 240 becomes width 401 and centre 40.5. `getLut.js`
calls `generateLut` with width, centre and voiLUT (line 15), and
`getVOILut.js` builds the linear LUT for that call: its lines 1 to 7
define `generateLinearVOILUT`, whose `c - 0.5` and `w - 1` cancel that +1
exactly, and its export switches on a `voiLUT` sequence, never on the
function name. The `voiLUTFunction` the CPU fallback stores, at
`createViewport.js` 29 and `computeAutoVoi.js` 13, is never read by the CPU LUT build. So
every CPU target without a VOI LUT Sequence draws the received range linearly: 127.5 at 40 for the
LINEAR_EXACT source, and 127.820 for a LINEAR source at 40 over 400,
whose range -160 to 239 converts to 400 over 40. Ocelli never converts:
the pair and function travel verbatim and the process resolves the
function against them itself.

### HLD, quoted

`docs/hld/04-boundary-and-data-path.md` section 5.1:

> Small, infrequent, one call per user intent: set camera, set VOI, activate tool, load series. **Never one call per pointer move.** Pointer streams are normalised in TypeScript and batched into a single packed command buffer per animation frame.

`docs/hld/23-performance-rules.md` section 26:

> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

`docs/hld/15-lut-chain.md` section 18, stage 2 of the chain:

> | 2\. VOI LUT | Modality → Display | Window centre/width with a function, or a VOI LUT Sequence |

and section 18's implementation rule:

```text
Implement it once, in ocelli-pixel, and let the shader read the parameters — do not let a second copy of this logic appear anywhere.
```

`docs/hld/15-lut-chain.md` section 18.3, the two centre rows of the fixture
table and its READ THIS ROW:

> | 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
> | **READ THIS ROW** At the window centre the two functions differ by 0.32 of 255. That is invisible to a human comparing screenshots and immediately visible to a pixel diff. It is the entire argument for building the oracle before writing the code it validates. |

`docs/hld/07-concurrency-and-typescript.md` section 10:

```text
- Tool interaction state machines; the geometry and hit-testing behind them is Rust, in ocelli-geom
```

### DICOM PS3.3

The window pair is Window Center `(0028,1050)` and Window Width
`(0028,1051)`, multi-valued, and the pairs travel in file order with the
Window Center and Width Explanation at the same position. The VOI LUT
Function is `(0028,1056)`.

The units rule, PS3.3 C.11.2.1.2, fetched by the lead during design round 1
and quoted from that fetch: the windowing transformation applies **after
any Modality LUT or Rescale Slope and Intercept**. So the copied pair names
modality values, and a target applies it to its own modality values. This
is why a cross-modality copy is meaningful and why no rescale check exists
in the floor.

The LINEAR function is PS3.3 C.11.2.1.2.1, transcribed character by
character in `docs/hld/15-lut-chain.md` section 18.2, which requires
`w >= 1` and takes `c' = c - 0.5` and `w' = w - 1`. SIGMOID is C.11.2.1.3.1
and LINEAR_EXACT is C.11.2.1.3.2, in the same block.

There is no PS3.3 copy in this repository or on this machine's path, so
this plan has not read the standard itself. The units sentence above comes
from the lead's round-1 fetch and the formulas from the HLD's quotation.
The tree's own citations agree with them: `crates/ocelli-pixel/src/lut.rs`
lines 306 and 663 cite C.11.2.1.2 and C.11.2.1.3, the window list docstring
at `examples/folder-viewer/src/preview.rs` line 3748 cites C.11.2.1.2.2 for
the pairs in file order, as does the slot reader's docstring at line 2181.
The implementer checks every citation against the current edition before
the LLD repeats it, as F-209's lead amendment already requires.

### The tree's current copy, quoted

`examples/folder-viewer/src/page.html` `copyWindow`, line 7821, the index
rule:

```js
  const win = source.overrideWindow;
  const preset = win ? null : source.activePreset;
  // The file window index travels too. A target reads it against its own
  // list, and one past it shows that target's first window.
  const index = win || preset ? 0 : (source.windowIndex || 0);
```

and the commit, lines 7836 to 7838:

```js
    vp.overrideWindow = win ? { center: win.center, width: win.width, fn: win.fn, from: win.from } : null;
    vp.activePreset = preset;
    vp.windowIndex = index;
```

The override copy is already numeric. The preset copy sends the token. The
file window state sends `source.windowIndex`, an index the target reads
against its own list, which is the defect.

The record the copy should read instead is what the source's own request
names. `requestGrey`, page.html lines 3638 to 3650, sends
`X-Ocelli-Window-Center`, `X-Ocelli-Window-Width` and
`X-Ocelli-Window-Function` from `chosen`, the record's `overrideWindow`, and
otherwise `X-Ocelli-Window-Index` only when the resolved index is above 0
and `X-Ocelli-Series-Window` for an auto eligible image. `seriesHeader`,
line 3265, sends the series window text unchanged,
`entry.center + " " + entry.width`, and `askSeriesWindow` keeps the reply's
strings as they arrived, page.html lines 3335 and 3367.

The frame-resolved function the process applies at draw time is resolved
per frame with top-level fallback, `voi_function` at
`examples/folder-viewer/src/preview.rs` lines 2279 to 2286 through
`resolved_text` and `TopLevelFallback::Allowed`, and named by
`function_label` at lines 2255 to 2261. The scan and inspect reply's
`windowFunction` field is the top-level attribute alone, preview.rs lines
3598 to 3603, which is the gap S2 closes.

## What the specification does not cover

The HLD has no linked viewport section and no synchronizer section. F-209's
plan recorded that research section 10 rows 17 and 18 tag synchronized
scroll, window and zoom as SHOULD. The cornerstone synchronizer is quoted
above and is the floor. What neither names, and this plan decides:

1. **Which pair is "the source viewport's window centre and width" in the
   file window state.** Decided: the pair the source's own record names for
   the state it just committed, resolved in `fileWindowNumbers` below.
2. **Where the VOI function travels from.** Decided, amended by the
   round 2 ruling S2: from the same listed entry as the pair. preview.rs writes
   the frame's resolved VOI function into every window row of the scan and
   `/inspect` JSON, built from `voi_function` (preview.rs 2279 to 2286)
   through `function_label`, so the pair and the function come from one
   entry and cannot disagree. The auto state's function is always
   LINEAR_EXACT, because the process applies `VoiFunction::LinearExact` to
   an automatic window unless the request names another, preview.rs line
   1670. A preset resolves at LINEAR, preview.rs line 1636. The last drawn
   `shownWindow` is not the source, because `applyGrey` writes it from the
   reply, page.html line 3190, and a cache hit paints it synchronously
   before `copyWindow` runs, which is why AC10 and AC16 drop the cache.
   This is a measured departure from the floor, stated in Deviations.
3. **The refuse rule.** Decided: when the source's record cannot name a
   pair, nothing is sent and the target keeps whatever window an earlier
   copy gave it until the next committed change. The one exception, from
   the lead's round-1 ruling D1: a colour source in the file state copies
   the state, `overrideWindow` null, `activePreset` null and
   `windowIndex` 0, because a colour record names no pair and the state
   copy is what the index copy did. Without it, Reset in a colour source
   leaves a copied drag override standing on the colour target.
4. **The corner word on a copied target.** Decided: `manual`, the existing
   word for an override that is not a region, which is what a linked drag
   target shows today. F-279 edits this same branch after this story, see
   Dependencies.
5. **Reset, the file row and the auto row all send numbers.** Closed by
   the lead as option (a) of round 1's Open question 1. The pinned
   assertions are rewritten in this story.
6. **Invert.** Decided, from the round 2 ruling D4, which corrects
   round 1's S2: the copy carries no invert, matching the floor for the
   stack viewports every page cell is. StackViewport's `setInvertColorCPU`
   and `setInvertColorGPU` (1028 to 1060) fire no event, `setVOIGPU`'s
   detail (1162 to 1167) carries no invert, and `invertStateChanged`
   exists only in BaseVolumeViewport.js, so the synchronizer's
   `syncInvertState` arm cannot fire for a stack target. The `#invert`
   button calls only `showIndex`, page.html lines 1727 to 1732, so it
   redraws the viewport and starts no copy. A target the user inverted
   keeps its invert through any copy.
7. **The order against F-280.** Stated under Dependencies.
8. **A row whose function cannot be resolved.** `voi_function` refuses a
   `(0028,1056)` text that is none of the three names, and in that case the
   row's function is written as the empty string and `fileWindowNumbers`
   sends nothing, `if (!entry.fn) return null`. The floor does the same:
   `toLowHighRange` throws at windowLevel.js line 23 for a function it does
   not name, so cornerstone sends nothing there either. The source's own
   file-state request for such a file refuses at draw, `file_window_of`
   preview.rs line 1320, so this corner cannot make a drawn source and its
   target disagree.

## Problem and reproducer

Two CT series in one folder, linked. Series A stores two pairs, centre 40
width 400 and centre 200 width 1000. Series B stores centre 100 width 300
and centre 30 width 80. Layout 2 by 1, A in cell 0 outlined, B in cell 1,
the Window link on. Press Reset in cell 0. Cell 0 reads `WW 400  WL 40`.
Cell 1 today reads `WW 300  WL 100`, because `copyWindow` sent it
`windowIndex` 0 and it read that index against its own list. The two linked
viewports disagree, which is exactly the quietly wrong state the story
names.

The same happens on a file window row click. On a CT source the three CT
presets are the first three rows, so A's file window at index 1 is the
fifth row. Pressing key 5 in A sends index 1, and B shows its own slot 1,
centre 30 width 80, not A's centre 200 width 1000. Clicking what looks
like A's second row is the trap the round-1 draft fell into, because rows
1 to 3 there are the Soft tissue, Lung and Bone presets.

A W/L drag does not reproduce it, because the drag commit already copies
the numeric `overrideWindow`. That is why the defect survived F-209's
review: the drag path and the file path diverge.

Reproducer command today: run the release viewer, open the two-series
folder, and do the sequence above. The permanent reproducer is the new
browser suite of AC1 and AC2, which is written first and watched fail, per
`implement-feature.md` step 2.

## Scope, API and compatibility

In scope:

- `copyWindow` in `examples/folder-viewer/src/page.html`, rewritten so the
  file window state sends the source's numbers and function.
- One new page helper, `fileWindowNumbers`, beside it, returning the pair
  and the function from the source's own record.
- The window rows of the scan and `/inspect` JSON in
  `examples/folder-viewer/src/preview.rs`, which gain the frame's resolved
  VOI function, written from `voi_function`, and the row-shape assertions
  in `examples/folder-viewer/tests/preview.rs` that pin them.
- The `link-window` hover sentence on page.html line 1099.
- The page-contract assertions in `examples/folder-viewer/tests/preview.rs`
  that pin the old behaviour, named under AC12 and AC13.
- The CT reset assertion of F-239's AC28 in
  `examples/folder-viewer/tests/browser/colour.mjs`, lines 345 to 348.
- The linked Reset assertion of F-227 in
  `examples/folder-viewer/tests/browser/auto.mjs`, `observeLinked`,
  `linkedProblems` and the header comment at lines 26 to 27.
- A new browser suite `examples/folder-viewer/tests/browser/window-link.mjs`,
  registered in `bin/ocelli.sh` under `viewer-browser`.
- README wording.

Out of scope, unchanged:

- `refreshFrameWindows`. The frame's function arrives on the reply's own
  rows, so the page stores nothing new and the round 2 field is deleted.
- The preset copy: a preset still travels as its token, gated by
  `presetOffered`, because presets are process dictionary rows, not file
  windows, and F-209's amendment refuses a preset where it is not offered.
  Where it is offered the target resolves the same numbers, at LINEAR,
  `preview.rs` line 1636.
- The override copy for a drag, a region window or a copied override:
  already numeric, unchanged.
- `X-Ocelli-Window-Index` itself, `effectiveIndex`, `windowInfo`,
  `windowsKnown` and the whole `/preview` request path for a viewport's own
  state. A viewport that is not a link target still resolves its own list,
  and a per-frame file's own request still resolves its function per frame,
  preview.rs line 2280.
- `/link`, `linkState`, the scroll and zoom copies, reference lines.
- The `#invert` button and every invert path. No copy carries invert, per
  What the specification does not cover item 6.
- Rotation, flips, pan and zoom. Not copied, as today.

The new `copyWindow` and `fileWindowNumbers`, in full:

```js
// A window committed in the outlined viewport goes to every other shown one
// that can take it. The source's own numbers travel, as cornerstone3D
// 5.8.2's VOI synchronizer sends them: a linked viewport receives the
// centre and width the source shows, never a place in a window list, so
// linked series whose files carry different windows show the same values.
// No invert travels: the floor's stack viewports report no invert change
// and their event carries none, so a target the user inverted keeps it.
// Rotation, flips and pan are not copied.
function copyWindow(source) {
  if (!links.window || source.cell !== activeCell) return;
  const image = currentImage(source);
  if (!image || !drawable(image.info)) return;
  const win = source.overrideWindow;
  const preset = win ? null : source.activePreset;
  const shown = win || preset || image.info.colour ? null : fileWindowNumbers(image, source);
  for (const vp of shownViewports()) {
    if (vp === source) continue;
    const target = currentImage(vp);
    if (!target || !drawable(target.info) || Boolean(target.info.colour) !== Boolean(image.info.colour)) continue;
    if (win) {
      vp.overrideWindow = { center: win.center, width: win.width, fn: win.fn, from: win.from };
      vp.activePreset = null;
      vp.windowIndex = 0;
    } else if (preset) {
      // A preset goes only where the local process offers it.
      if (!presetOffered(target, preset)) continue;
      vp.overrideWindow = null;
      vp.activePreset = preset;
      vp.windowIndex = 0;
    } else if (image.info.colour) {
      // A colour source names no pair. The state copy is what the index
      // copy did: the target returns to its own file window state, so a
      // Reset clears a copied drag override here as anywhere.
      vp.overrideWindow = null;
      vp.activePreset = null;
      vp.windowIndex = 0;
    } else if (shown) {
      vp.overrideWindow = { center: shown.center, width: shown.width, fn: shown.fn, from: "manual" };
      vp.activePreset = null;
      vp.windowIndex = 0;
    } else {
      // The source's own record names no pair, so nothing is sent and the
      // target keeps whatever window an earlier copy gave it until the
      // next committed change.
      continue;
    }
    vp.windowChoice = (vp.windowChoice || 0) + 1;
    vp.draftWindow = null;
    showIndex(vp, vp.viewIndex);
  }
}

// The pair and function the source's file state applies, from the source's
// own record: the listed entry the source's own request names, or the
// series window when the image stores none. The entry carries the frame's
// resolved VOI function beside its pair, written by the process. Null when
// the record cannot name one, so the copy sends nothing rather than a
// guess.
function fileWindowNumbers(image, view) {
  const listed = windowInfo(image);
  if (listed.windows.length === 0) {
    if (!autoEligible(image)) return null;
    const entry = seriesWindows.get(image.seriesKey);
    if (!entry) return null;
    const center = Number(entry.center);
    const width = Number(entry.width);
    // The text travels as it arrived, the value the viewport's own request
    // sends in X-Ocelli-Series-Window. The automatic window is checked
    // under LINEAR_EXACT unless a request names another function.
    if (!(Number.isFinite(center) && Number.isFinite(width) && width > 0)) return null;
    return { center: entry.center, width: entry.width, fn: "LINEAR_EXACT" };
  }
  if (!windowsKnown(image)) return null;
  const index = effectiveIndex(image, view);
  if (index == null) return null;
  const entry = listed.windows[index];
  if (!entry || entry.center == null || entry.width == null) return null;
  if (!(Number.isFinite(entry.center) && Number.isFinite(entry.width) && entry.width > 0)) return null;
  // An unknown (0028,1056) arrives as an empty fn. The source itself
  // refuses such a file at draw, and the floor sends nothing there either,
  // so the copy sends nothing rather than a guess.
  if (!entry.fn) return null;
  return {
    center: entry.center,
    width: entry.width,
    fn: knownFunction(String(entry.fn))
  };
}
```

The preview.rs side, one rule: `window_rows` (preview.rs line 3847)
resolves `voi_function(multi, frame)` once per frame and writes its
`function_label` text into every `WindowRow` it returns, and
`push_window_rows` (preview.rs line 3778) writes it into each row's JSON
object after `label`, as `"fn"`. What the field emits is what
`voi_function` returns. No `(0028,1056)` anywhere in the frame's
resolution gives `"LINEAR"`, because `voi_function`'s `None` is
`VoiFunction::Linear` (preview.rs 2281), the name `file_window_of` draws
under. A top-level value gives its own name only through
`TopLevelFallback::Allowed`, which `resolved_text` resolves with
(preview.rs 2235 to 2236). Any `Err`, an unknown name or a non-text
value, gives the empty string, and that case must not take an `.ok()?`
path: `window_rows` already refuses through `.ok()?` on its slot reads
(preview.rs 3851 to 3854), and adding one for the function would empty
the whole list on a file the copy can still name a pair from. The `Err`
writes `""` into the rows and nothing else changes. This lands in the
scan JSON and the `/inspect` JSON alike, because both are the same
`InspectParts` reply through `frame_fields` (preview.rs 3442), and on
every frame, because the rows are per frame.

Compatibility: with the Window link off, `copyWindow` returns on its first
line and the page reads exactly as after F-245. With the link on, the
changed cases are the file window state copies, Reset, a file row and the
auto row, which now send the source's pair and function. Three target
kinds change behaviour against today, per the state table: an MR target now
takes the CT pair instead of reading the index against its own list, a
target with a VOI LUT Sequence takes the pair and leaves its LUT state, and
a per-frame target takes the pair and the frame's function on any frame. A
link target leaves its own file window state for the manual state, so its
window list shows no highlighted row, the same as a linked drag target
today. A target's own Reset still returns it to its own file window. The
process refuses a request that names an index and numbers together,
`preview.rs` `validate_frame_request` lines 454 to 460, and the new copy
never builds such a request, because a copied target sends only the numeric
headers. The row JSON gains one key per row, which the window list UI does
not read (it picks `label`, `center` and `width`, page.html line 4728) and
which the mark-document types do not name (checked, `mark-documents.d.mts`
has no windows field).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| W/L drag release, `onPointerUp` mode `wl` | `copyWindow` | links.window on, the dragged cell outlined | Each same-kind target commits the copied override and refetches |
| Region window, `applyRegion` through `chooseWindow` | `copyWindow` | same | The numeric override copy, otherwise unchanged |
| Preset row, `chooseRow` through `chooseWindow` | `copyWindow` | Token gated by `presetOffered`, unchanged | Preset target resolves the same preset, others keep their window |
| File window row, `chooseRow` through `chooseWindow` | `copyWindow`, now numeric | The source's list entry at the clicked index | The target's request carries the source's pair and function, no index header |
| Auto window row, `chooseRow` through `chooseWindow` | `copyWindow`, now numeric | The source's series window entry | The target's request carries that pair, LINEAR_EXACT and no index header |
| Reset, the `#reset` button through `resetView` | `copyWindow`, now numeric | The source's file state pair | Same as the rows above |
| Stored default on a series load, `chooseWindow` with `propagate: false` | none | No copy, F-205's AC16 rule | A linked viewport keeps a reader set window, unchanged |
| Window rows of the scan and `/inspect` JSON | `window_rows` and `push_window_rows` in preview.rs, the frame's resolved function | Every row of every reply | Each row carries `"fn"`, the frame's `function_label` text |
| MR target of a CT source | `copyWindow` | Same kind is colour-ness, not modality | The MR target now takes the CT HU pair, which matches the floor and changes today's behaviour |
| Target with a VOI LUT Sequence | `copyWindow` | The numeric branch does not read `voi_present` | The target takes the pair and leaves its LUT state |
| Per-frame target | `copyWindow` | The pair applies on any frame | The target's request carries the pair and the frame's function, no index |
| `/preview`, `serve.rs` and `preview.rs` | `FrameRequest` numeric branch | Headers from the page | The pair and function applied, the reply names them |

Units and ownership: the pair is in modality units, because the numeric
copy runs only between monochrome images and PS3.3 C.11.2.1.2 puts the
window after the Modality LUT and Rescale. A colour override copy travels
verbatim in display units, as today. The pair and function travel verbatim:
the copy moves the source's own numbers and name and adds no conversion.
Selection, which pair, belongs to the source's record. Refusal, when no
pair can be named, belongs to `fileWindowNumbers`.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Source in the file state, windows on the file | Reset or a file row | Each same-kind target gets the numeric override with the source's pair and function, and refetches | A target the record cannot name keeps its own window and state |
| Source auto eligible, series window known | Reset or the auto row | Targets get the series entry's pair as an override, the text unchanged, function LINEAR_EXACT | No entry, nothing sent |
| Source colour, file state | Reset or any copy trigger | Same-kind colour targets get the state copy, `overrideWindow` null, `activePreset` null, `windowIndex` 0 | No pair is named and none is invented |
| Source has a VOI LUT Sequence and no Window Center | Reset | Nothing sent, targets keep whatever an earlier copy gave them | `fileWindowNumbers` returns null, `autoEligible` is false |
| Source per frame, frame list not yet answered | Reset | Nothing sent | `windowsKnown` false, no guess |
| Source per frame, any frame, list answered | Reset or a row | Targets get the frame's own pair and the frame's resolved function, both from the rows | No function-only refusal exists |
| Source has an override, preset or copied window | Any copy trigger | The override travels verbatim, otherwise unchanged from today | None |
| MR target, CT source | Any copy trigger | The MR target now takes the CT HU pair, which matches the floor and changes today's index read against its own list | A modality check is the wrong implementation |
| Target with a VOI LUT Sequence | Any copy trigger | The target takes the pair and leaves its LUT state, because the numeric branch does not read `voi_present` | An index copy today refuses or faults there |
| Per-frame target, any frame | Any copy trigger | The target takes the pair on that frame | The frame list state does not gate a copied pair |
| Colour source, monochrome target, or the reverse | Any copy trigger | Skipped by the kind guard, unchanged | Both records untouched |
| A target request is in flight when the copy lands | `showIndex` | The in flight reply's cache key no longer matches, `pumpMain`'s `moved()` re runs for the new key | No stale paint, the existing guard |
| The user inverted a target by hand, then any copy | the copy | The target keeps its invert, as the floor's stack path leaves it | No invert write exists to remove |
| An invert change with no window commit | the `#invert` button | The viewport redraws, no copy runs | The button calls `showIndex` only, page.html 1727 to 1732 |

Invariants: the source's corner and a copied target's corner show the same
`WW` and `WL` after every copy trigger, whatever the two files store, and a
copied target's picture is drawn with the source's function, so at the
window centre the two agree to the process's own arithmetic. The pair and
the function come from one listed entry, so a copy can never name a pair
from one frame and a function from another. A second invariant, unchanged:
a viewport that is not a link target never changes state from another
viewport's commit.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| A copied target window | `copyWindow` writing the target record | The target's `windowChoice`, bumped before the redraw | The target's own successful `/preview`, painted through `applyGrey` | A failed fetch keeps the record and shows the fault in the sentence, as today. An identical repeated copy is idempotent, the same pair sets the same record and the cache answers it |
| The source's own window | Its own setter, unchanged | `windowChoice` on the source | Unchanged | Unchanged |
| The series window entry | `ensureSeriesWindow`, F-227 | The `seriesWindows` map per open | Unchanged | A refused series stores nothing and the copy refuses with it |
| A frame's window rows and their function | `refreshFrameWindows`, one `/inspect` per frame | `image.frameWindows` per image | Unchanged | A failed inspect keeps the scan's list and disables its file rows, as today |

No new external resource, no device, no worker and no file is acquired. The
copy is synchronous record writing followed by the target's existing fetch
path, so there is no new commit point to recover and no side effect before
the record write except the `windowChoice` bump, which is the guard itself.

## Numbered acceptance inventory

The browser suite is
`examples/folder-viewer/tests/browser/window-link.mjs`, written first and
watched failing. It writes its own folder of synthetic series, following
`link.mjs`'s slice writer for the single-frame CTs, `window.mjs`'s
`enhanced` writer and `item` helper at line 263 for the per-frame and VOI
LUT Sequence files, and `colour.mjs`'s fixture style for the RGB file, and
starts the release viewer with `OCELLI_PORT=0`, reads the URL it prints,
and observes through `page.route("**/preview")`, capturing
`route.request().headers()` and the fetched response's headers before
`route.fulfill`, the pattern of `changed.mjs` line 903 and `colour.mjs`
line 433, plus the `.overlay.br` corner text read as the first line, the
pattern of `preferences.mjs` line 205. A `settle` helper waits on
`inflight.size === 0` and `!activeViewport().mainBusy`. A request is
attributed to a cell by its `x-ocelli-file` header, one file per fixture
series.

The fixture series:

- **A**, CT, pairs centre 40 width 400 and centre 200 width 1000, `VOI LUT
  Function` LINEAR_EXACT, no explanations, so the labels are Window 1 and
  Window 2.
- **B**, CT, pairs centre 100 width 300 and centre 30 width 80, `VOI LUT
  Function` SIGMOID, no explanations, so a copied function is provably the
  source's and B's own corner line is exact.
- **A2**, MR, monochrome, no window, no VOI LUT Sequence and no `VOI LUT
  Function`, auto eligible.
- **C**, MR, one window, centre 500 width 1000.
- **D**, CT, a top level VOI LUT Sequence `(0028,3010)` with one item and
  no Window Center, built with the `item` helper.
- **P**, an enhanced CT with per-frame windows on every frame, built with
  `enhanced`'s shape and one added element per frame item,
  `shortEl(0x0028, 0x1056, "CS", text(fn))` inside the `(0028,9132)` item,
  the VR the existing fixtures write for this tag, `colour.mjs` line 97.
  Frame 0 stores centre 40 width 400 with LINEAR_EXACT, frame 1 stores
  centre 200 width 1000 with SIGMOID, and there is no top-level window and
  no top-level `(0028,1056)`.
- **R**, one RGB file, in the style of `colour.mjs`'s `rgb-interleaved`.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Layout 2 by 1, link window on, A outlined in cell 0, B in cell 1. Reset in A. B's next `/preview` request carries `x-ocelli-window-center: 40` and `x-ocelli-window-width: 400` and carries no `x-ocelli-window-index` and no `x-ocelli-window-preset` | `window-link.mjs`, the reset case, route request headers | The index copy, which for a Reset sends no window header at all, and for a row click sends the index | integrated, `bin/ocelli.sh gate viewer-browser` |
| AC2 | The same sequence. B's `/preview` reply carries `X-Ocelli-Window-Center: 40` and `X-Ocelli-Window-Width: 400`, and after the reply settles B's corner reads the full line `WW 400  WL 40  manual`, not its own `WW 300  WL 100  Window 1` | `window-link.mjs`, the reset case, response headers then the `.overlay.br` first line | Resolving the copied index against the target's own list, which shows only in the corner and not in the request | integrated, `viewer-browser` |
| AC3 | Key 5 in A, the file window at index 1, which is the fifth row because the three CT presets come first. B's request carries centre 200, width 1000, no index, and B's corner reads `WW 1000  WL 200  manual` | `window-link.mjs`, the row case | The target reading its own slot 1, centre 30, width 80, corner `WW 80  WL 30  Window 2` | integrated, `viewer-browser` |
| AC4 | A W/L drag in A to a known pair. Both corners read the dragged pair on release, and nothing is copied while the drag moves | `window-link.mjs`, the drag case, plus `window.mjs` staying green | Dropping the override copy, or copying during the drag | integrated, `viewer-browser` |
| AC5 | Layout 2 by 2, A outlined in cell 0, B in cell 1, C in cell 2. A preset in A reaches B: B's request carries `x-ocelli-window-preset` and B's corner names the preset. C is not sent it: C keeps its own window, state and corner, with no request and no fault | `window-link.mjs`, the preset case | Sending the preset token to an MR image, or a numeric preset copy that bypasses the offered gate | integrated, `viewer-browser` |
| AC6 | Layout 2 by 1, A2 outlined in cell 0, B in cell 1, A2's series window resolved by its own first draw. Reset in A2. B's request carries the pair of A2's own `X-Ocelli-Series-Window` text, split into `x-ocelli-window-center` and `x-ocelli-window-width`, no index, and `x-ocelli-window-function: LINEAR_EXACT` | `window-link.mjs`, the auto case | Sending nothing, an index, or no function header, which `preview.rs` line 1646 draws at LINEAR instead of the auto state's LINEAR_EXACT at line 1670 | integrated, `viewer-browser` |
| AC7 | Layout 2 by 1, A outlined in cell 0, D in cell 1. Step 1, Reset in A. D's request carries the copied pair and D draws it, because a numeric window does not read `voi_present`. Step 2, Reset in D. No request leaves D's copy for A, and A's record, corner and picture are unchanged | `window-link.mjs`, the refuse case. The sequence element follows the `item` helper of `window.mjs` line 263 | Sending D's last drawn window, the stale pair of step 1, or an index. The two steps are what make a stale send observable | integrated, `viewer-browser` |
| AC8 | A colour series as a target. Any copy trigger in A, monochrome. R's record, picture and invert are unchanged, skipped by the kind guard. The colour source's own case is `colour.mjs` line 333, kept green by the colour state copy: after Reset in a colour source the colour target's record is `[null, null]`, not a copied drag override | `window-link.mjs`, the kind case, and `colour.mjs`'s unchanged assertions at lines 329 and 344 | Dropping the same kind guard, or the refuse branch absorbing the colour state copy, which leaves the drag override standing after a colour Reset | integrated, `viewer-browser` |
| AC9 | A stores `VOI LUT Function` LINEAR_EXACT and B stores SIGMOID. Reset in A. B's copied request carries `x-ocelli-window-function: LINEAR_EXACT`, the source's function, and its reply names `X-Ocelli-Window-Function: LINEAR_EXACT` | `window-link.mjs`, the function case | Keeping the target's own function as the floor's field set does, which would send SIGMOID, or no function header, which `preview.rs` line 1646 draws at LINEAR, the 0.32 of 255 divergence of HLD 18.3 at the window centre | integrated, `viewer-browser` |
| AC10 | After a copied window on B, B is made the outlined cell. `dropCache()` runs, then Reset on B, so B is now the source. B's own file-state `/preview` request is seen after Reset, and B's corner returns to its own full line `WW 300  WL 100  Window 1` with its own list row highlighted again. A, the target, takes B's own pair: A's request carries centre 100, width 300 and `x-ocelli-window-function: SIGMOID`, and A's corner reads `WW 300  WL 100  manual` | `window-link.mjs`, the recovery case, `dropCache()` before Reset as `colour.mjs` line 310 does, the source's own request by `x-ocelli-file`, request headers from A and the corner and row highlight on B | A target pinned with no way back to its own window, the copy not running from B, or a copy reading the drawn window, which with a warm cache would already equal the record at copy time | integrated, `viewer-browser` |
| AC11 | F-239 AC28 updated. The CT reset case asserts cell 2's record is null and cell 3's record is the copied pair `{ center: 40, width: 400, fn: "LINEAR", from: "manual" }`. The colour reset case at 330 to 333 stays untouched | `colour.mjs` lines 345 to 348, updated | Reverting either half, the colour copy gaining numbers or the CT copy losing them | implementation, `cargo test -p ocelli-folder-viewer` runs the page contract, `viewer-browser` runs colour.mjs |
| AC12 | The page contract also pins if(!entry.fn)return null inside fileWindowNumbers and a new unknown-function row whose list remains intact and fn is empty. `copyWindow` contains `fileWindowNumbers(image, source)` and no longer contains `vp.windowIndex = index;`. `fileWindowNumbers` contains `seriesWindows.get(image.seriesKey)`. `resetView` still calls `copyWindow`. The pin at `tests/preview.rs` line 493, written by F-213 as its amendment 2 to F-209's copy, is rewritten to this. The pin at line 9437, written by F-227, stays true and only its comment and error text are rewritten | `preview.rs` `the_page_offers_a_folder_picker` line 493 and `the_page_draws_a_series_at_its_automatic_window` line 9437 | Resolving an empty fn through knownFunction and sending LINEAR for a source refused at draw, the guard missing, the index copy returning, or a copy that reads the series map outside `fileWindowNumbers` | implementation |
| AC13 | The hover sentence names the numeric rule and no longer says a file window past an image's own list shows that image's first usable window. The assertion is a new check inside `the_page_links_viewports`, which today pins only `id="link-window"` at line 4908 and no sentence text | `preview.rs` `the_page_links_viewports`, the sentence pinned by fragment, and the prose gate | The old sentence surviving beside the new behaviour | implementation |
| AC14 | Layout 2 by 2, A outlined in cell 0, C in cell 1, D in cell 2, P in cell 3. Reset in A. C's request carries centre 40, width 400, no index and no preset, D's request carries the same pair and draws it, and P's request carries the same pair with `x-ocelli-window-function: LINEAR_EXACT` on its current frame with no index. No fault anywhere | `window-link.mjs`, the cross-kind case | A modality check refusing C, the index copy sending each target to its own list, or a refusal on D or P | integrated, `viewer-browser` |
| AC15 | Retired by the round 2 ruling D4. The floor's stack viewports report no invert change and carry no invert in the event, so the copy writes none and nothing observes one | not applicable | not applicable | not applicable |
| AC16 | A preset applied in A, then `dropCache()`, then Reset in A. A's own file-state `/preview` request is seen after Reset, by `x-ocelli-file` with no window headers. B's copied request carries A's file pair and `x-ocelli-window-function: LINEAR_EXACT`, the file's function, not the preset's LINEAR | `window-link.mjs`, the preset then reset case, `dropCache()` before Reset as `colour.mjs` line 310 does, the source's own request and the copied request's function header | The last drawn function, which with a warm cache already equals the record at copy time because `resetView` calls `showIndex` before `copyWindow` and a cache hit paints through `applyGrey` synchronously. With the cache dropped the drawn function at copy time is the preset's LINEAR, so a drawn-window read goes red | integrated, `viewer-browser` |
| AC17 | Layout 2 by 1, P outlined in cell 0 on frame 1, A in cell 1, P's frame list settled, then `dropCache()`, then Reset in P. A's request carries `x-ocelli-window-center: 200`, `x-ocelli-window-width: 1000` and `x-ocelli-window-function: SIGMOID`, P's frame-1 pair and frame-1 function from the rows, and no index. P's own file-state request is seen after Reset | `window-link.mjs`, the per-frame source case, frame 1 reached by one ArrowDown, the navigation the suites use, and settled on `inflight.size === 0` | Reading the function from the top-level attribute, which P does not carry, so the scan's top-level windowFunction is the empty string and `fileWindowNumbers` returns null and nothing is sent, or sending frame 0's LINEAR_EXACT, or an index | integrated, `viewer-browser` |
| AC18 | F-227's linked Reset assertion rewritten. `observeLinked` computes `source` before pressing Shift+R, as the series entry object `{ center, width }`, then settles the other cell on the full expected line, `settle(page, { prefix: "WW " + source.width + "  WL " + source.center + "  manual" }, other)`, and `linkedProblems` asserts `after.line === "WW " + source.width + "  WL " + source.center + "  manual"`, the source's own series window pair with the copied word. Its first check compares the pairs, `!seen.own || seen.own === "WW " + seen.source.width + "  WL " + seen.source.center + "  Auto window"`, because with `source` an object the old `seen.own === seen.source` could never fire (the round 4 ruling SM1). A settle on the suffix `  manual` alone would return at once, because the cell already ends that way after the drag. `linkedProblems` reports the new expectation and the header comment at 26 to 27 states the new rule | `auto.mjs` `observeLinked` and `linkedProblems`, run by the registered `viewer-browser` arm at `bin/ocelli.sh` line 252 | The old F-227 rule, where a linked Reset returns the target to its own series window, which is the index copy's behaviour and reads `Auto window` with the target's own pair, or a settle that returns before the repaint because it matches the dragged line's own suffix | integrated, `viewer-browser` |

AC15 is retired rather than renumbered, so the ruling references to AC16
and the round 1, 2, 3 and 4 records stay addressable. Its row states why.

External evidence: none owed. The story needs no corpus, no oracle and no
idle host measurement. The `viewer-browser` gate needs Chromium and a
release viewer build, which is the registered CI job, not the floor.

## Approach

1. Write `window-link.mjs` with the fixtures of AC1 to AC10, AC14, AC16
   and AC17 and watch it fail against the current page.
2. Add the row function in preview.rs, `window_rows` and
   `push_window_rows`, and update the row-shape assertions in
   `tests/preview.rs`, then rewrite `copyWindow` and add
   `fileWindowNumbers` in `page.html`, as given under Scope.
3. Rewrite the line 493 pin, rewrite the line 9437 comment and error text
   with the new `fileWindowNumbers` pin beside it, add the sentence
   assertion to `the_page_links_viewports`, update the colour.mjs CT reset
   assertion at 345 to 348, and rewrite `observeLinked`, `linkedProblems`
   and the header comment in `auto.mjs`.
4. Register the suite in `bin/ocelli.sh` after `link.mjs`, in both the gate
   list string at line 70 and the runner at line 244.
5. Update README step 4. Run the focused checks, then
   `bin/ocelli.sh gate viewer-browser`.

Fixtures first, per `implement-feature.md` step 2, and the row-shape
assertions are updated in the same change that adds the field, because the
exact strings at 7765, 8166 and 8203 and the `row` helper at 7527 pin the
old shape.

Rejected alternatives:

- **Sending `shownWindow` at copy time.** The source's shown window lags its
  commit whenever the new state's grey is not applied synchronously, which
  happens on a Reset after a cache eviction and while a series window is
  still wanted. The copy would send the previous state's pair and, worse,
  its previous function, which for an auto image is LINEAR against the
  process's LINEAR_EXACT. The record is what the source's own request
  names, so it is exact whenever it is available at all. AC10 and AC16
  drop the cache precisely so this wrong implementation stays observable.
- **Deferring the file state copy to the source's reply.** Correct but a
  larger restructure of `applyGrey`'s callers, and it is F-280's pump
  territory. The record covers every case the reply would, except the
  refuse cases, where the plan refuses rather than guesses.
- **Copying the target's own function, the floor's field set.** The floor
  keeps the target's `VOILUTFunction`, and our wire format draws a numeric
  request with no function at LINEAR, `preview.rs` line 1646. The source's
  function reproduces the source's picture, which is the story's outcome,
  and the departure is measured in Deviations.
- **A new `from: "linked"` word.** It adds a corner word, doc sentences and
  test expectations for no observable gain over `manual`, which a linked
  drag target already shows.
- **A `windowFunction` field beside the rows, stored by
  `refreshFrameWindows`.** The round 2 shape. It reads the top-level
  attribute, so a per-frame source whose `(0028,1056)` lives only in the
  Frame VOI LUT Sequence is refused, which is the round 2 ruling D3. The function
  travels on the rows instead and `refreshFrameWindows` stays as today.
- **Reading the scan's top-level `windowFunction` for frame 0 and the rows
  for other frames.** Two sources for one value and a branch that can
  disagree with itself. One entry carries both.

## Dependencies, write ownership and resources

Depends on F-209, done, which owns `copyWindow`, the link menu and the
`link-window` sentence, and on F-245, integrated at `ac962c64` with only
AC8 owed, which made this page the one showcase. Nothing F-274 needs from
F-245 is missing, and the DICOMweb remote display stays unavailable until
F-202, so the link operates on local series only.

**Order against F-202**, which makes the remote display available: if
F-202 lands first, `window_rows` calls the crate's `frame_voi_function`
(F-202 plan line 1551) and the copy keeps F-202's skip of a viewport
showing a remote frame (F-202 plan line 2638). If F-274 lands first,
F-202's call-site census (F-202 plan line 1561) gains `window_rows`.

**Order against F-279 and F-280, the round 3 ruling D1.** F-280 lists the
linked copy among its setters and routes it through `chooseWindow`. The
order is F-274, then F-279, then F-280. F-274 lands first and
`copyWindow` keeps its shape, F-279 makes its one-line label edit inside
the rewritten function, and F-280 folds the copy into `chooseWindow`
last, as it already must for every setter. This replaces F-280's own
recommendation that it go first (F-280 plan line 231). F-280 is being
told that folding `copyWindow` in means re-deriving this story's AC10 and
AC16 discriminating mechanism, the dropped cache and the source's own
file-state request after Reset, and AC12's `resetView` pin, because its
entry point removes the `copyWindow(vp)` call from `resetView` (F-280
approach item 4). F-274 does not depend on F-280 in the backlog and lands
cleanly without it.

**Order against F-279**, which builds after this story: its item 1 is one
line inside this story's rewritten `copyWindow`, changing the override
branch's `from: win.from` to `from: "manual"`, the line this plan carries
at the override-copy branch, so a region window's copied target shows
`manual` while the region source keeps `region`. Until F-279 lands, a
copied override carries the source's own `from` word, which is today's
behaviour and no AC of this story asserts against it.

Writes:

- `examples/folder-viewer/src/page.html`
- `examples/folder-viewer/src/preview.rs`, the row function in
  `window_rows` and `push_window_rows`
- `examples/folder-viewer/tests/preview.rs`, the line 493 pin rewrite, the
  line 9437 comment and error text rewrite with the new
  `fileWindowNumbers` pin beside it, the new sentence assertion in
  `the_page_links_viewports`, and the row-shape assertions at the `row`
  helper of line 7527 and the exact strings at 7765, 8166 and 8203
- `examples/folder-viewer/tests/browser/colour.mjs`, the CT reset assertion
  at 345 to 348
- `examples/folder-viewer/tests/browser/auto.mjs`, `observeLinked`,
  `linkedProblems` and the header comment at 26 to 27
- `examples/folder-viewer/tests/browser/window-link.mjs`, new
- `bin/ocelli.sh`, one suite registration
- `README.md`
- `docs/lld/viewport.md`, at completion

The story row says TS. Like F-209, the plan also writes Rust, because
`preview.rs` pins the page's contract as Rust tests and now writes the row
field the page reads.

Shared files in S48, counted by searching each plan in this session, with
F-273's plan never opened and excluded from every search:
`page.html` is named as a write by F-202, F-247, F-248, F-249, F-250,
F-263, F-265, F-275, F-279 and F-280. `tests/preview.rs` is named as a write by
F-202, F-249, F-263 and F-275, and this story now joins them. F-277 states
it does not write `tests/preview.rs` and F-279 only reads it, checked in
F-277's plan at lines 1200 and 236. `src/preview.rs` is named as a write
by F-202, F-247, F-249, F-250, F-265 and F-277, which is the concurrency
set for this story's new Rust edit. F-246 is drafted without a write list
but delivers in the same showcase viewer. None of the plans in that set
touches `window_rows` or `push_window_rows`: F-202 is the only one naming
`window_rows` and it says the function keeps working unchanged (F-202
plan line 1536), so the row builder and its emitter have one writer, this
story. The `preview.rs` edits are
localized: one field in the row builder and assertions inside existing test
functions. The `page.html` edit is one function plus one helper and one
sentence. Serial within the wave, per the sprint's one-writer rule.
`bin/ocelli.sh`'s viewer-browser list is also touched by any story adding a
suite, so the registration lands with this story's commit. No GPU, no
device, no worker, no corpus and no ledger is touched.

## Verification and evidence reuse

AC12 includes the unknown-function row, list retained and `"fn":""`, and
the `fileWindowNumbers` empty-function guard pin. Deleting only that guard makes
AC12 RED while all browser controls, including AC17, stay GREEN. Separately,
reading the top-level function instead of the frame row makes AC17 RED
with or without the guard. Dropping the copied function also makes AC7 RED. These controls prevent
`knownFunction` from converting a refused empty function into LINEAR.


Focused:

```bash
cargo test -p ocelli-folder-viewer --test preview
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh clippy ocelli-folder-viewer
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate prose
```

`viewer-browser` runs the fifteen existing suites and the new one, so
`window.mjs`, `colour.mjs`, `auto.mjs`, `link.mjs` and `preferences.mjs`
are the regression set for the unchanged consumers. Evidence is invalid by
a `page.html`, `preview.rs` or suite change after the run, and by a viewer
binary rebuild.

Mutation controls, each watched red then reverted:

- Restore today's `copyWindow` body: AC1, AC2, AC3, AC6, AC7, AC9, AC10,
  AC11, AC12, AC14, AC16, AC17 and AC18 go red, and AC4, AC5, AC8 and
  AC13 stay green.
- Drop `fn` from the file-state copy's record: the copied request carries
  `X-Ocelli-Window-Function: undefined` (requestGrey, page.html line
  3641) and `parse_function` (serve.rs 3819) refuses it, so every copied
  target faults: AC2, AC3, AC6, AC7, AC9, AC10, AC11, AC14, AC16, AC17 and
  AC18 go red, and AC1 stays green because its request headers still
  travel.
- Send the drawn function instead of the record's, the deleted
  `shownWindow` read: AC10 and AC16 go red, because the dropped cache
  leaves the previous state's function drawn at copy time. AC6 and AC9
  stay green under it, because the source's drawn function equals its
  record's in those cases, which is why AC16's preset step and the dropped
  cache exist.
- Read the scan's top-level `(0028,1056)` instead of the row's `fn`:
  AC17 goes red, because P names its function only per frame, so the scan's top-level
  windowFunction is the empty string and `fileWindowNumbers` returns null and
  nothing is sent. AC9 and AC16 stay green under it, because their files
  carry the function at the top level, which is why AC17 exists.
- Drop the same kind guard: AC8's kind half and `colour.mjs`'s colour case
  go red.
- Let the refuse branch absorb the colour state copy: `colour.mjs`'s colour
  reset case at line 333 goes red, because the colour target keeps the
  copied drag override.
- Make the refuse case send the source's last drawn window: AC7 goes red
  at its step 2, because step 1 gave D a drawn window to send.

The series window text travels unchanged per the lead's round-1 ruling S7,
matched to `seriesHeader` and the keep-as-arrived rule of
`askSeriesWindow`. No AC fails on it today, because the `/series-window`
reply formats `f32` values with Display and the text is already canonical,
so a `Number` round-trip would send the same headers. The rule is kept as
a convention and the exact-text comparison of AC6 would catch any future
non-canonical text.

No benchmark subject changes. `viewer.window_step` and the other registered
subjects are untouched, because the copy adds no request and no allocation
beyond the record write. If the lead wants it, the F-245 acquisition
procedure covers a before and after run, and nothing in this plan claims a
number.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. The copy moves two numbers and a word
  inside the page. Grey bytes still travel only from the local process to
  the page, as today
- Render-loop allocation: none. The copy writes records and bumps a
  counter. The target's fetch path is the existing pre-sized one
- unsafe: none
- Tier A (WebGPU): n/a. The story opens no device and adds no shader. The
  window reaches the pipeline as a command, HLD section 5.1, and the
  pipeline's tier behaviour is unchanged
- Tier B (WebGL2): n/a, same reason
- Tier C (CPU): n/a, same reason. The preview's CPU LUT path already draws
  every window the copy can name

All three rows are answered. There is no tier in which the copy behaves
differently, because the copy is page record writing and the window is
applied by the existing process pipeline on every tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| contract | AC12 and AC13, the page carries the numeric copy, the refuse rule, the series entry read inside `fileWindowNumbers` and the new sentence | `examples/folder-viewer/tests/preview.rs` |
| contract | The row function: the `row` helper at 7527 and the exact-string assertions at 8166 (`late_per_frame`) and 8203 (`own_window_frames`) gain `"fn":"LINEAR"`, neither file carrying a `(0028,1056)` anywhere, and `enhanced_frames` at 7765 gains `"fn":"LINEAR_EXACT"` from its per-frame item. One new row case plants a `(0028,1056)` naming an unknown function: its list stays intact with `"fn":""`, resolved by `voi_function` per frame, and the same case pins `if (!entry.fn) return null;` inside `fileWindowNumbers`, the round 4 ruling SM2's step | `examples/folder-viewer/tests/preview.rs` |
| browser | AC1 to AC10, AC14, AC16 and AC17, the observable route headers and replies, corner text and record states | `examples/folder-viewer/tests/browser/window-link.mjs` |
| browser | AC11, the updated F-239 reset assertion and the unchanged colour guard | `examples/folder-viewer/tests/browser/colour.mjs` |
| browser | AC18, the rewritten F-227 linked Reset assertion | `examples/folder-viewer/tests/browser/auto.mjs` |

No fixture row. The story performs no pixel and no geometry arithmetic. The
arithmetic that turns the copied pair into grey is the process's existing
LUT chain, already covered by the section 18.3 fixtures in
`crates/ocelli-pixel`, and the copy must not grow a second copy of it, HLD
section 18.

## Parity surface covered

None. `docs/hld/B-parity-surface.md` has no synchronizer row. Its VOI LUT
functions row, line 27, counts the three functions, which this story does
not change. F-209 recorded the same for the link itself.

## Deviations

Cornerstone's CPU fallback keeps a target VOI LUT Sequence rather than
replacing it with the copied range (`createImage.js` 319,
`getDefaultViewport.js` 43, `getVOILut.js` 24 to 28). Ocelli instead applies
the copied pair on that target (AC7 step 1, AC14), matching the default GPU
path. On GPU, SIGMOID to SIGMOID matches. The differing combinations are
SIGMOID target of a non-SIGMOID source and SIGMOID source into a non-SIGMOID
target.

On Reset from a source carrying only a VOI LUT Sequence, Cornerstone
synthesizes a pixel-range window (`createImage.js` 325 to 329,
`StackViewport._resetProperties` and `_getVOIRangeForCurrentImage`).
Ocelli sends nothing because the source itself offers no numeric pair.


none. No HLD text is touched, so no `D-NN` row is written. The departures
from the cornerstone floor is stated plainly, per the round 2 ruling S1,
recomputed by the round 3 ruling S1 and again by the round 4 ruling DF1,
and decision D14's measured-divergence rule.

**The copy sends the source's VOI function, where the floor keeps the
target's.** Against the floor's GPU path the departures are exactly two:
a SIGMOID target of a non-SIGMOID source keeps its function under the floor
and takes the source's here, and a SIGMOID source into a non-SIGMOID target
keeps the target's function under the floor. SIGMOID to SIGMOID matches. AC9 is the control that fails if the departure is
reverted, because B stores SIGMOID and the copied request must still say
LINEAR_EXACT. For LINEAR and LINEAR_EXACT this story's copy is the
faithful translation of the floor's GPU range, not a departure: the floor
derives the range through the source's function (`toLowHighRange`, quoted
above) and the target's GPU path applies exactly that range
(`transferFunction.setRange`, StackViewport 1153). Worked through, a
LINEAR_EXACT source at 40 over 400 sends the range -160 to 240, and a
LINEAR target draws 127.5 at the centre, the same picture the source's
own centre, width and function resolve to here.

For a target without a VOI LUT Sequence, the CPU departure is a SIGMOID source. Such targets draw the received range linearly. A
CPU target carrying a VOI LUT Sequence keeps that LUT, while Ocelli applies
the copied pair. cornerstone 5.8.2's CPU fallback implements only the linear
LUT: `setVOICPU` (StackViewport.js 1061 to 1092) converts the received
range with `toWindowLevel` and stores width and centre only, `getLut.js`
calls `generateLut` with width, centre and voiLUT, and `getVOILut.js` 1
to 28 uses `generateLinearVOILUT` unless the viewport carries a voiLUT, the stored `voiLUTFunction`
(`createViewport.js` 29, `computeAutoVoi.js` 13) never read by the CPU LUT build.
`toWindowLevel`'s +1 cancels its `c - 0.5` and `w - 1`, so every CPU
target without a VOI LUT Sequence draws the received range linearly: 127.5 at 40 for a LINEAR_EXACT
source at 40 over 400 (range -160 to 240, 401 over 40.5) and 127.820 for
a LINEAR source (range -160 to 239, 400 over 40). Against the CPU path
for targets without a VOI LUT Sequence the departure is a SIGMOID source, whose curve the CPU target
replaces with the linear draw of its range. Ocelli sends the pair and
the function verbatim, so the target draws the source's picture through
either path. The measured reason the function must travel is HLD section
18.3's fixture: at centre 40 and width 400, LINEAR and LINEAR_EXACT put
the window centre 0.32 of 255 apart, 127.819 against 127.500. Our wire
format draws a numeric request that names no function at LINEAR,
`preview.rs` line 1646, so a copy without a function would show the
target a different picture from the source's at the same numbers, which
is the quietly wrong class this story exists to remove.

## LLD impact

`docs/lld/viewport.md`, the Linked viewports section, gains two sentences:
the page's window copy sends the source's numeric pair and function, as
cornerstone3D 5.8.2's `voiSyncCallback` sends `voiRange`, and refuses when
the source's record names no pair. No invert sentence is written, because
no copy carries one. No other LLD file is touched. The row function is not
an LLD change today: no `docs/lld/` file documents the inspect reply's
windows array, checked by searching the directory for `voiLuts` and
`windowsPerFrame`, and the shape is pinned by the contract tests instead.

## User-facing documentation impact

- `README.md` lines 370 to 379, one paragraph. The sentence "A file window
  is sent by its place in the list, and a viewport whose image lists fewer
  windows shows its first usable one." is replaced by the numeric rule:
  the outlined viewport's own window centre and width travel, so series
  whose files carry different windows show the same values. The sentence
  "Reset is copied as Reset, so a monochrome viewport whose image stores
  no window returns to its own series' automatic window." is replaced:
  Reset copies the source's own window numbers, a viewport's own Reset
  returns it to its own window, and a source whose record names no window
  sends nothing.
- `examples/folder-viewer/src/page.html` line 1099, the `link-window`
  sentence, reworded the same way.
- `examples/folder-viewer/src/use.html`: no change. Searched this session
  for the copy wording, the file carries no window-link sentence.
- `examples/folder-viewer/src/more.html`: no change. The `#series` card
  says the Link menu turns on synced window and describes no copy
  mechanism, so it has no stale sentence about the index. Searched this
  session for the old wording.

## Open questions

1. **The file state copy on Reset, the file row and the auto row rewrites
   pinned assertions from completed stories, including F-227's linked
   Reset in auto.mjs.** Affects AC1, AC2, AC3, AC6, AC11, AC12, AC14,
   AC17 and AC18, and the writes to `preview.rs`, `colour.mjs` and
   `auto.mjs`. Options: (a) as planned, the numeric copy on all three
   triggers, and the `preview.rs`, `colour.mjs` and `auto.mjs` assertions
   are rewritten in this story, (b) numeric only on an explicit file row
   click, keeping Reset as Reset. **Closed by the lead in design round 1
   as (a)**, on the story's own words, "instead of the index", and because
   option b leaves the S1 smell alive for the most common trigger. Round 3
   confirmed the consequence: under (a), auto.mjs's `observeLinked` and
   `linkedProblems` go red and are rewritten here, AC18. Recorded here so
   the approval carries the answer.
2. **The refuse rule when the record names no pair.** Affects AC7 and the
   `fileWindowNumbers` contract. Options: (a) send nothing, the target
   keeps its own window until the next committed change, (b) send the
   source's last painted window when it is fresh for the current state.
   **Closed by the lead in design round 1 as (a), with D1's colour fix**:
   the state copy for a colour source in the file state is the one
   exception, because a colour record names no pair and the copy must
   still clear a copied override. Option b needs a freshness test the page
   does not have, and its failure mode is the stale pair of the rejected
   alternative in Approach. Recorded here so the approval carries the
   answer.
