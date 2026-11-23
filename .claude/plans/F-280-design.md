# F-280, Viewer window has one owner

**Status**: approved
**Epic ref**: E38.70
**Sprint**: S48
**Estimate**: 1w (provisional lead suggestion, not measured and not capacity-approved, per `docs/sprints/allocation.json`)

## Lead amendment after implementation, 2026-11-20

Written by the coordinator after the independent implementation reviews
(.claude/reviews/F-280-independent-pass-1.md to pass-3.md). The page gained
mechanisms and decisions this plan did not state. Each is recorded here. Where
an earlier sentence is superseded it is named and the earlier text stays.

- **The remote fold writes no local window field.** On a viewport a remote
  pair owns, `remoteChooseWindow` bumps `windowChoice` once per accepted
  choice, a refused one returning before the bump, and writes none of the
  four local window fields, because F-202's AC6 requires the local series to
  return byte-identical after a remote display. These sentences say the
  commit writes the four fields and are superseded on that point for remote
  viewports only: the round-2 lead ruling D1 (the "D1, LEAD RULING" of the
  design round 2 amendment), item 7 of the In scope list, item 8 of the list
  under "What the specification does not cover", item 11 of the Approach,
  and the `chooseWindow` row of the state transitions table, whose "unless
  the viewport is remote" binds only to the `showIndex` reissue. Recorded by
  the coordinator on 2026-11-21 after the composition gate-fix review.
- **The trial's own abort controller.** The window trial fetches under its
  own `AbortController`, the `trialAbort` in `chooseWindow`, which nothing
  aborts. Every trial now runs to completion, including one superseded by a
  newer choice and one orphaned by `loadSeries`, `resetViewports`,
  `remotePrepareActivation`'s `mainAbort.abort()` or a hidden cell. Each still
  posts its file and holds its `inflight` entry until it settles. `still()`
  keeps the commit right, so no pixel is wrong, but the cancellation those
  callers relied on is gone.
- **GREEN on the old source, superseded in five places.** D8, the AC7 row,
  the AC13 row in both its behaviour cell and its RED cell, and the sentence
  "AC4, AC7 and AC3's colour arm are GREEN on both sources" all claimed AC7 and
  AC13 pass on the old source. Both are RED on the old source, because there
  the trial fetched under `vp.mainAbort.signal` and every `showIndex` aborts
  that signal, dropping the held trial as an `AbortError`. Both are GREEN
  after the trial carries its own controller. The sentence reads "AC4 and
  AC3's colour arm are GREEN on both sources".
- **OQ4 option (a), ruled.** The wording of option (a) did not survive the
  later rounds. The coordinator ruled it from AC15's row: one settled draw of
  an unchanged tile set paints a given tile once. The page implements it as a
  skip in `paintTiles` of a tile whose `node.paintedKey` equals the key it
  would paint, applied only while the file is open and not in
  `changedFiles`, because a changed file is a different drawn state at the
  same key. The rule depends on every canvas reset clearing the key, which
  happens at exactly three sites: the undrawable branch and the catch inside
  `paintTiles`, and `showFault`'s canvas loop, which clears `paintedKey` and
  `paintedImage` beside its 1 by 1 resize. It is a memo over every caller,
  the widest rule that is correct, not the smallest one at the two triggers.
  The operator may replace this ruling at completion.
- **AC15 gains a fault arm.** `observeKindTilesAcrossFault` with
  `kindTilesAcrossFaultProblems` in window.mjs is AC15's red-capable control
  for the fault path: in Four images, onto an unreadable slice and back, every
  painted tile returns to width 32 with its gold greys.
- **The remote W/L drag arm.** Approach item 11 and the routing row say the
  remote choice enters `chooseWindow`. The remote drag arm calls
  `remoteChooseWindow` directly, because `chooseWindow` is async and its
  returned Promise cannot gate the arm. The call is equivalent:
  `chooseWindow`'s only work before its remote return is the waveform
  refusal, and `remoteChooseWindow`'s own owner check refuses any viewport
  the remote owner does not hold.
- **Recorded decisions.** AC16 gained an inserted Reset so its drag arm starts
  from the settled file window. AC11 reaches frame 1, confirms the
  `/inspect` hold caught a request and waits on the frame list, so it goes
  red if the series-window guard on the frame-list repaint is removed. D9's
  declared-reset list gains the `remotePrepareActivation` row, as the LLD and
  the census carry it.
- **A trial never joins a pending job.** `fetchGrey` gives a `purpose: "trial"` call no `inflight` join, so a trial asks under its own request, controller and `still()` even when a render is already asking the same key. A joined trial inherited the render's guard and signal, and its own epoch bump dropped it uncommitted with the copy it owed. A trial whose key equals a pending render's on a cache miss therefore sends a second `/preview`, a Reset from an inverted view at the file window among them.
- **The render yields to a newer choice.** When `pumpMain` drops a reply only because the choice epoch moved, with the load token, index, image and key unchanged, it stops instead of asking again, so no request for the pre-choice state follows the trial's own.
- **The choice the render yielded to owes the draw on every ending.** The yield raises a per-viewport owed-draw mark, unless the last accepted paint already shows that image and key (`adoptGrey` records the key beside `paintedImage`). Any accepted paint clears the mark. The viewport's in-flight tag holds the choice epoch of its newest trial, and only that trial's ending clears it. The entry point's commit pays the mark by its own draw. Its refusal, abort and superseded exits, `applyRegion`'s three refusal returns and the render after its loop re-issue the draw once, and only when the tag is empty, so a superseded trial never releases a newer trial's wait and a refused choice never leaves a stale frame or invert on screen (D1 of review pass 5, D1 and D2 of review pass 6).
- **The tile-mode video residual.** Under What the specification does not
  cover: the single-view video arm commits through `showIndex` when the stack
  moved during the trial. The tile branch goes through `publishVideoGrid`,
  whose `current()` requires the same index and image, so a video choice held
  across an image move in Four images is dropped, not committed. The state
  stays consistent and nothing is drawn wrong. Review pass 2 found the
  residual and no control exercises the single-view arm.

## Lead amendment after design round 1

The independent review of round 1 found 9 defects, 8 smells and 5 nitpicks. It confirmed keeping `chooseWindow` rather than a new owner object, the 18.2 and 18.3 transcriptions, the cornerstone citations (WindowLevelTool.js 42, 48, 94, 211, 227, `voiSyncCallback` setProperties), most page.html cites, the F-205 hold, that `windowChoice` is a real per-viewport epoch compared after every await in `chooseWindow` and `applyRegion`, the tiers, and the prose. The lead ruled, and this revision is written to the rulings. Each ruling names where it landed. All page.html and tests/preview.rs line numbers in this revision were re-read on this tree this session, with the command named where the fact matters. Sibling plans are cited by grep pattern and section, never by line number, because they move between rounds. Each pattern was run in this session and resolves. The pattern is the cite. A line number beside a pattern is only where the pattern landed today.

**Landing order, lead ruling.** F-280 lands LAST in S48, after F-245's integration, after F-274, F-279 and F-275, and after F-202, F-248, F-263 and F-265 where they touch the same lines. This replaces the round-1 recommendation that F-280 go first (the round-1 Dependencies paragraph). The final shapes the sibling plans define are routed in, sibling by sibling:

- **F-274** (window link sends the numeric window) lands before F-279, and F-280 lands after both. F-274's own order ruling is `grep -n "the order is F-274, then F-279, then F-280" .claude/plans/F-274-design.md` and its order-against-F-279 paragraph is `grep -n "Order against F-279"`. F-274's rewritten `copyWindow` carries the override-copy branch found by `grep -n "vp.overrideWindow = { center: win.center" .claude/plans/F-274-design.md` (line 826 today), and its `fileWindowNumbers` helper by `grep -n "function fileWindowNumbers"` (864 today). F-280 folds each per-target write of that body into `chooseWindow`.
- **F-279** (S46 review hygiene) edits that same override branch's one line to `from: "manual"` (the lead ruling paragraph at `grep -n "ends manual, an existing word" .claude/plans/F-279-design.md`), so a copied override arrives at `chooseWindow` already carrying `from: "manual"` while the region source keeps `region` (the same block, and AC1 at `grep -n "observeLinkedRegionDropsLabel"`). F-279's colour region arm commits one pair through `chooseWindow` (`grep -n "A region window on a colour frame, through luminance"`), which is already the entry point.
- **F-275** (pooled series window after a file changes) adds the discard loop inside `askSeriesWindow` (`grep -n "the discard in askSeriesWindow" .claude/plans/F-275-design.md`) and its round-2 amendment pins `seriesWindowRefused.add` exactly twice, both inside `ensureSeriesWindow` (`grep -n "exactly twice, both inside"`). F-280's change to the series-window failure path is written so the count does not move, and F-275's AC9 pin is updated in the same change if the final shape does move it. F-275's Dependencies already says a later F-280 moves the pins with the calls (`grep -n "If F-280 lands first"`).
- **F-202** (the remote display) adds `vp.remoteDisplayed`, puts the field check in `loadSeries`, `showIndex`, `chooseRow` and `chooseWindow`, `resetView`, and the drag modes, ahead of the bail (`grep -n "ahead of the !currentImage(vp) || vp.tileMode bail" .claude/plans/F-202-design.md`), dispatches presets and Reset to the remote path while the field is true (the routing table, `grep -n "The routing table (D5)"`), and skips `copyWindow`, `copyZoom` and the link scroll for a viewport whose field is true (the same block). F-280 keeps those guards ahead of the entry point body for the local route and folds the remote window setter into the entry point. Round 2's lead ruling D1, below, puts the fold in this story's scope, reversing the round-1 sentence that this story writes no line of the remote path.
- **F-265** (the ECG waveform display) adds `vp.signalDisplayed` and refuses the image controls while it is true, one named sentence, "Not available on a waveform." (`grep -n "Not available on a waveform" .claude/plans/F-265-design.md`). On such a viewport `chooseWindow` is not reached. `applyGrey`, `scheduleLive` and `paintTiles` return at their entries while the field is true (`grep -n "return before any write"`).
- **F-248** (the histogram panel) writes page.html (`grep -n "cannot have concurrent writers" .claude/plans/F-248-design.md` names its writer list) but adds no window setter. F-248 rebases onto whatever has landed. Its window band is a display over the histogram fed from `applyGrey` and the live drag (`grep -n "the window band stays" .claude/plans/F-248-design.md`), which the entry point does not change. The band reads `dragWindow()` (page.html 7364), so the Compatibility transients reach it too, declared under Compatibility.
- **F-263** (the advanced tools) writes page.html and no window path. Grep this session for `chooseWindow|copyWindow|resetView` in F-263-design.md returns nothing.

Expected line moves are to be re-read at implementation. F-202, F-248, F-263 and F-265 all write page.html, so every page.html line this plan cites moves before F-280 starts. The facts below were checked on this tree. The implementer re-reads each cited line on the landing base, as every sibling plan's amendment section already requires.

**D1, the commit rule is windowChoice plus loadToken plus no draft.** A window choice belongs to the viewport, not to one image. cornerstone keeps VOI as a viewport property across image index: `getViewportVOIProperties` reads the current VOI at every drag callback (WindowLevelTool.js 42, 48) and writes it back on the same viewport (94, 211, 227), whatever image the stack shows. The keeping itself is `StackViewport.js` `_getInitialVOIRange` at 1705 to 1707, read this session at the pinned oracle's checkout: `if (this.voiRange && this.voiUpdatedWithSetProperties) { return this.voiRange; }` returns the viewport's own range before the new image's window is read. The entry point's `still()` drops the image-identity and viewIndex terms and keeps `token === vp.loadToken && choice === vp.windowChoice && !vp.draftWindow`. If the image moved while the trial was in flight, the state commits anyway and `showIndex` draws the current image at it. The colour-kind reset in `showIndex` (page.html 3059 to 3066 today) runs only for a drawable destination, compares with the viewport's last drawable colour kind, and gains a `windowChoice` bump, so a monochrome trial cannot commit onto a colour image, and the undrawable branch (3092 to 3103) gains only an epoch bump, preserving the window across an unreadable slice. The preset-not-offered clear at 3070 already removes a preset that the new image does not offer before any draw. The drag does not stop cine on a W/L press (`stopPlay` at page.html 5183 fires only for the SHAPES arm), wheel and ArrowDown after a drag, Shift R during cine, and a linked target moved by link scroll (applyLink's `showIndex` at 7775) are all image moves that keep the choice. New AC16 asserts it. The round-1 sentence "the viewer's behaviour on the happy path is identical to today in the end state" is corrected in Compatibility: the end state is identical, and two transients change, the corner at the reply instead of the gesture, and a choice held across an image move now commits where today it is dropped.

**D2, the stale-draft check is dropped.** Scope item 4 and Approach item 7 of round 1 are gone. Only one live request is in flight (page.html 5070 to 5072) and `liveDirty` re-arms at 5093, so the last live paint already names the newest draft the machinery had. An equality check would drop the one reply the preview has while a newer one is fetched, which starves the live preview. AC10 is rewritten: after the pointer stops, the last live paint names the final draft.

**D3, the N6 guard and its reachable case.** The repaint `refreshFrameWindows` triggers gains `!seriesWindowWanted(vp, currentImage(vp))`, matching 3151. The guard is keyed on the viewport's current image, like 3104 and 3151, so AC11 builds the case where it bites: `enhanced` (window.mjs 272) or the `writeMultiframe` shape (window.mjs 375) supplies the per-frame multiframe, plain no-window slices of the same series supply the auto-eligible images, the current image is an auto-eligible one and the multiframe is a later tile, and both `/series-window` and `/inspect` are held. When the current image is itself the per-frame multiframe the guard passes, because a per-frame image is never auto-eligible (`autoEligible`, page.html 3248 to 3251, reads `listed.windows.length === 0`). That residual is today's shape at 3104 and 3151 too and is stated under What the specification does not cover rather than silently narrowed.

**D4, the Rust write set.** `examples/folder-viewer/tests/preview.rs` joins the write set. The pins this plan breaks are rewritten to the new shape: line 493's `vp.windowIndex = index;` in `copyWindow`, line 1097's `if (propagate) copyWindow(vp);` rewritten with the captured `wasActive` argument, line 9439's `resetView` contains `copyWindow(vp);`, the `askSeriesWindow` assertions at 9365 and 9377, and the F-214 amendment 5 needle at preview.rs 929 (round-2 ruling D3, below). A new census pin counts the window-field assignments outside the entry point's commit block. The round-1 sentence "No Rust file changes" is corrected. The focused checks gain the folder-viewer Rust tests.

**D5 and OQ2, the series-window failure is sticky, with one in-job retry.** Any definite answer from the process is sticky for the open: the 400 `window` decision (serve.rs 2405 to 2409), a 400 with any other `X-Ocelli-Error` code, and a 410 after the re-post rounds are used up (page.html 3344). A rejected fetch or a non-busy 5xx gets one retry inside the job before it becomes sticky. A series never moves from per-image windows to the pooled window mid-open. The round-1 "the next showIndex asks once more" is withdrawn, the tagged result is withdrawn, no new pump arm is needed, and `ensureSeriesWindow`'s catch keeps its `seriesWindowRefused.add`. OQ2 is closed.

**D6, the refusal notice is guarded by the active cell.** `windowNotice` is one global string (page.html 1380) and `setWindowNotice` (2462) renders it in the one sentence element of the active viewport through `showSentence` (2455). The entry point's refusal notice is written only when `vp.cell === activeCell`. AC6 asserts the source's sentence and the target's corner and greys.

**D7, copies carry only the window.** A routed copy's `next` carries the window fields and nothing else. No invert travels, per the F-274 round-3 ruling D4 (F-274 plan, `grep -n "Retired by the round 2 ruling D4" .claude/plans/F-274-design.md`). If any sibling still copies non-window state with the window, it travels inside `next` and commits with the window or not at all. AC17 asserts a target the user inverted keeps its invert through a copy.

**D8, every control has a request to hold.** `fetchGrey` returns on a cache hit and sends nothing (page.html 3577 to 3578), so each new control's precondition guarantees the request it holds is issued: AC5 ArrowDowns under a preset first so slice 2's file-window grey was never drawn, AC6's copied key is a miss on the target, AC7's reader preset differs from the stored default, AC13's preset was never drawn before, AC12's precondition makes the refusal repaint a hit.

**D9, the declared resets.** Every window write outside the entry point is a reset tied to a loadToken or image change that invalidates trials: `loadSeries` (page.html 2880 to 2883, under the loadToken bump at 2870), the colour-kind change in `showIndex` (3060 to 3065, gaining the choice bump), the preset-not-offered clear (3070), the undrawable Reset clear inside `resetView` (never an ordinary scroll clear), `resetViewports`' `Object.assign(vp, fresh)` at 4539 under the loadToken bump at 4526, the live draft creation in `onPointerMove` (5264, the draft itself and not a choice), the drag commit's draft clear before `chooseWindow` (round-2 ruling D2), the routed `resetView`'s draft clear for the Reset-during-a-live-drag case (round-2 smell 8), the hidden-cell draft clear (7506, under the loadToken bump at 7503), `setActive`'s old-cell draft clear (7570, beside the liveToken bump at 7571), and the series maps (3285, 3286, 3288, under `cacheGeneration` at 3282). The `#invert` button writes `vp.invert` only (1727 to 1732), which is not a window field and bumps nothing. The invariant is reworded to "no choice commits outside the entry point". The census pin enforces the list.

**S1, Reset's window trial.** Invert joins the window trial: `resetView` keeps `vp.invert = false` (4645) before the call, and the trial captures `invert: vp.invert` (4826), so the reset window is fetched uninverted and a held Reset across an invert press composes as AC13 does. `resetView` also keeps its direct draft clear (4641 today) for the Reset-during-a-live-drag case, declared in D9's list (round-2 smell 8), because the trial's `still()` requires no draft and the drag's own commit would otherwise supersede the reset silently. `resetView` keeps its own synchronous `showIndex` (4653) for the geometric resets, which must repaint at once, and the window part paints at the commit. `copyZoom` ordering: `chooseWindow` is async, so `copyZoom(vp)` (4655) runs first and the copy fires later inside the commit. Today `copyWindow` runs before `copyZoom` (4654 to 4655). No copied value changes, because the copy reads records, not zoom. When the current image is undrawable, `resetView` directly clears the four window fields under that guard and bumps the epoch. Ordinary scrolling through the undrawable branch preserves the window.

**S2, the refusal repaint.** It happens only on the drag path, where the live preview has painted a draft the state no longer names. It is served from `takeGrey` and issues no request. On a cache miss it is skipped and the next draw heals the screen. AC12's precondition makes the pre-drag grey cached, so the control exercises the hit. The drag path names its discriminator: the routed drag commit passes a `repaint` option to the entry point (round-2 smell 2), and the repaint happens only when the option is present.

**S3, the corner between pointerup and the reply, and the copy latency.** Between pointerup and the reply the corner keeps naming the pre-drag window, because the state has not committed, while the screen shows the last live draft paint. Today the corner names the drag window at the gesture. The linked copy gains one round-trip of latency: today it fires at pointerup, under this story it fires at the commit. Both are declared in Compatibility.

**S4, the job's outcome and the tile paints.** The job's resolved value is the outcome every joined waiter sees (page.html 3280 to 3281), and the refusal recording happens once inside the job, not per caller. While the job runs, including its retry round, `seriesWindowWanted` is true and the tile paints at 3104 and 3151 do not fire. Once the job ends in a refusal the maps name the series, `seriesWindowWanted` is false and the paints fire at per-image windows. 3104's behaviour is unchanged by the retry.

**S5, the pump and the series window are declared setters.** The story row names the pump and the series window among the setters that go through one entry point. Declaring them as setters under the census, rather than routing their draws through `chooseWindow`, meets the story: the pump's draw is not a choice, and the series window is a pooled answer with its own shared job, and neither competes with a reader choice for the latest-window slot. Scope states this and proposes the backlog row wording for the coordinator.

**S7, the N3 probe.** AC15 probes the named trigger first: the tile paint after the wait at 3151 together with a 3104 or 4888 paint after the series window lands. The probe lives in the control's own `addInitScript`, the preferences.mjs `PAINT_PROBE` pattern (preferences.mjs 290 to 306). If the double paint does not reproduce, AC15 is a regression pin asserting the count is one, and N3 closes as option (c), the review's own "harmless".

**S8, the colour region held-late control.** A held-late control for F-279's colour region arm joins AC3's shape. On a colour image every preset row is disabled, so the newer choice is a second, unheld region drag or a Reset (round-2 ruling D5). It runs in colour.mjs beside F-279's own colour controls.

**OQ1, closed as (a) with invert in the window part.** The geometric resets apply at once, the window part waits for its reply and is refused independently. The refusal sentence names the window part only. AC5 and AC12 carry it.

**OQ3, closed as (a).** The linked-copy controls live in window.mjs beside the other held-window controls, sharing their helpers. The D9 replacement case is the exception: it re-derives F-274's own AC10 and AC16 and lands in F-274's own suite (round-2 ruling D9).

**OQ4, closed as reproduce first, with the S7 trigger.** The probe runs before any rule is chosen. Option (a) if the same tile set paints twice, option (c) if it does not reproduce.

**OQ5, closed as (a) with S2 and D6.** The refusal is the sentence line, guarded by the active cell, and the drag's refusal repaint restores the screen from `takeGrey`. The fault overlay stays for a frame that cannot be shown.

**N1, the probe lives in the init script.** Corrected from the round-1 Boundary section, which said the counting probe was "a counter on the viewport record". It is `page.addInitScript` code in the control, counting `putImageData` on the `[data-tile]` canvases exactly as preferences.mjs's `PAINT_PROBE` does at 290 to 306. No page edit carries test-only code.

**N2, HLD 07 quoted verbatim.** Section 10's bullets are quoted in a fenced block under Normative source, exactly as the file has them.

**N3, AC13's gold.** The inverted greys derive from the unrounded y under PS3.3 C.11.6's INVERSE then `display_index`, not from 255 minus a rounded byte. The preset is Bone, centre 300 width 1500, the pair window.mjs's own header derives as 83 and 0 at HU 40 and HU -800. The unrounded LINEAR y at HU 40 is `((40 - 299.5) / 1499 + 0.5) * 255 = 83.356` to three places, and `display_index` addresses the largest n with `n <= y + 0.5`, so the uninverted grey is 83, the file's own gold. At HU -800 the value clamps to ymin, y = 0.000, grey 0. INVERSE maps the stage-2 output through `255 - y` and `display_index` then addresses the largest n with `n <= y' + 0.5`, so the inverted greys at those two columns are `255 - 83.356 = 171.644` giving 172, and 255. The viewer's own order is the display byte first and `255 - byte` after (`examples/folder-viewer/src/preview.rs` line 10 and the `byte = 255 - byte` at 1498 to 1499, read this session). Both orders give 172 and 255 here, because `display_index` of 83.356 is 83 and `255 - 83` is 172, and the clamped row gives 0 then 255. The control asserts the `Bone` corner word and those greys, derived in the control's comment the way window.mjs's header derives 83 and 0.

**N4, the suite count is cited, not spelled.** The viewer-browser gate runs what `grep -c "node examples/folder-viewer/tests/browser/" bin/ocelli.sh` counts, 15 today, and registers new suites in the run list at bin/ocelli.sh 244 to 258 and the description at line 70.

**N5, old and new source results for every new control.** Each new AC row states its RED on the old source and GREEN on the repaired one, in the row, per arm where a row has arms.

## Lead amendment after design round 2

The independent review of round 2 found 10 defects, 9 smells and 7 nitpicks. It confirmed the D1 commit rule text and its image-move cases, the colour-kind block, every page.html line in D2, D6 and D9, the D5 sticky rule against serve.rs, D3, the AC13 gold (83.356, 0, 172, 255), the pins, the cornerstone cites, the tiers and the closed questions. The lead ruled on the rest, and this revision is written to the rulings. Each ruling names where it landed, and the round-1 text is corrected in place rather than restated here.

**D1, LEAD RULING, the remote setter fold is in scope.** F-202's plan says F-280 in S48 will move the remote setter into the one owner it builds (`grep -n "move the remote setter into the one owner" .claude/plans/F-202-design.md`) and that the setter stays separate only until F-280 lands, then "folds into the one owner" (`grep -n "folds into the one owner"`). The fold is this story's write. The remote viewport's window choice routes through the entry point: the routing table's window entries, the W/L drag, presets and Reset's window part, become entry-point choices committed at remote dispatch. Remote invert remains independent. F-202 returns no per-command receipt. A pending frame batch retains the choice epoch and is dropped at flush if superseded. The epoch, the commit rule and the copy are the entry point's. The commit block keeps F-202's own rule that `showIndex` and `commitLabels` never run for a remote frame, so on a remote viewport it writes the four fields and paints nothing locally. The remote setter joins the census (AC18): after the fold no window-field write exists outside the commit block and the declared resets. New AC19 pins that a pending remote batch built for an older choice is dropped after a newer choice on the same viewport. Its control lives in worker.mjs beside F-202's remote controls, which F-202 registers under viewer-browser before launcher.mjs (`grep -n "viewer-browser before launcher.mjs" .claude/plans/F-202-design.md`). worker.mjs joins the write set. The fold adds scope to a 1w story. The estimate stays the lead's provisional suggestion and the coordinator owns it.

**D2, amended after round 3.** `resetView` owns the undrawable-guarded four-field clear and epoch bump. `showIndex` bumps only the epoch when an image is undrawable, preserving the choice through scrolling. onPointerUp's new `vp.draftWindow = null` before `chooseWindow` joins the D9 declared list, so the AC18 census passes.

**D3, the F-214 amendment 5 needle.** tests/preview.rs 929 requires the page to contain the direct wl-drag write (`if (mode === "wl" && vp.draftWindow) {` followed by `vp.overrideWindow = {`, read this session). It is rewritten to the routed needle, keeping its intent that a drag commit clears the preset and the file window index through the override commit. It joins D4's pin list and AC18.

**D4, the drag-path controls arm after the live settles.** AC4, AC12 and AC16's drag arm do mouse.down and the moves, wait for `!activeViewport().liveBusy` and the settle, then arm the route, then mouse.up, and assert the held count is 1, so the hold catches the commit's request and not a live preview request. The reason is that `scheduleLive` sends the same window headers as the commit, requestGrey's `X-Ocelli-Window-Center`, `X-Ocelli-Window-Width` and `X-Ocelli-Window-Function` at page.html 3639 to 3641, so a route armed earlier cannot tell them apart.

**D5, LEAD RULING correcting round 1 S8, the colour arm's newer choice.** On a colour image every preset row is disabled: `windowRows` sets `blocked` for non-monochrome (4712 to 4717) and `chooseRow` returns on a disabled row (4802). So AC3's colour arm makes the newer choice a second, unheld region drag, through F-279's landed colour region arm, or a Reset.

**D6, AC5 drops the cache before Reset.** `schedulePrefetch` warms neighbour slices at the file window (page.html 3732 to 3755), so the reset trial's key can already be cached and no request would fire. AC5 calls `page.evaluate(() => dropCache())` before Reset, the pattern colour.mjs 310 uses, and asserts the held count is 1.

**D7, AC11's control sequence and the item export.** Assign instance numbers with the plain slice first and the multiframe next. Hold `/series-window` from page start, ArrowDown to multiframe frame 1 with `/inspect` held, ArrowUp to the plain slice, then Shift+G and release `/inspect` first. `tileImages` looks forward, so the multiframe lies in its four-image window. `item` is exported from window.mjs, which joins the write set as an export change.

**D8, AC13 is a regression pin.** Today's `still()` (4830) has no invert term and the invert handler (1727 to 1732) bumps nothing, so the composition holds on the old source. AC13 states GREEN on old and new source and pins the composition.

**D9, the F-274 replacement re-derived.** F-274's AC10 and AC16 drawn-function mutation is replaced by a linked held-across-slice case: use a named synthetic `heldResetDistinctWindows` pair whose slices carry LINEAR 40/400 and SIGMOID 100/300, call `dropCache()`, hold Reset's trial in A, ArrowDown, then release, and B's copied request must carry the file pair and function, not the pre-Reset drawn window. The round-2 claim that AC5 and AC6 carry the replacement is retired, because AC5 has no linked target. Landed in Verification.

**D10, LEAD RULING, the copy commits on the captured active cell.** `copyWindow` returns when `source.cell !== activeCell` (page.html 7822). Under the fold the copy fires at the commit, so a focus change between gesture and reply would drop it. The entry point captures whether the source was the active cell at gesture time and copies on that captured value when the reply commits. New AC20: drag in A, click B before A's reply lands, release, and the other linked targets carry A's window.

**Smells, all landed.**

1. F-274 is cited by grep pattern throughout, and the plan states that F-274's unknown-function skip (`grep -n "if (!entry.fn) return null;" .claude/plans/F-274-design.md`) makes no `chooseWindow` call for that target. In Scope item 4, Approach item 5 and AC18.
2. S2's repaint names its discriminator: a `repaint` option key passed by the drag path. Chosen over repainting on every hit, which would repaint refusals on paths whose screen already names their state. In Scope item 2, Approach item 3 and AC12.
3. `copyWindow` gains a `signalDisplayed` skip beside F-202's `remoteDisplayed` skip, pinned by the census. In Scope item 4, Approach item 5 and AC18.
4. AC9 counts asks: the 400 `window` case expects exactly 1, a fulfilled non-busy 500 case expects exactly 2. In AC9.
5. AC10 and AC16's drag arm fix the drag pixels so the pair is known and derive the greys under C.11.2.1.2.1 in the control's comment, chosen over the corner-only assertion because both rows judge paints. In AC10 and AC16.
6. AC16 states RED or GREEN per arm. In AC16.
7. AC7 waits until the reader's request settles before releasing the paint hold. In AC7.
8. Reset during a live drag clears the draft, declared as a D9 reset. In the D9 list, S1 and AC18.

**Nitpicks, all landed.**

1. The line-22 prose semicolon is two sentences. In the round-1 amendment.
2. N3 states the viewer's own invert order and that both orders give 172 and 255 here. In N3.
3. D1 cites StackViewport.js 1705 to 1707 for cornerstone keeping VOI across images. In D1 and the cornerstone subsection.
4. AC15 says the probe is extended per tile, because `PAINT_PROBE` counts one total `__tilePaints` (preferences.mjs 290 to 306). In AC15.
5. Approach item 8 states the D5 retry counter is separate from F-275's discard rounds in the same loop. In Approach item 8.
6. F-248's band reads `dragWindow()`, which shows the pre-drag transient too, declared under Compatibility. In Compatibility and the round-1 F-248 bullet.

## Lead amendment after design round 3

The coordinator applied the recovered round-4 brief. The independent Codex
pass found a missed colour-kind transition before the undrawable branch,
two stale claims and three documentation issues. The revised rules below
retain the last drawable colour kind across unreadable slices. The review
record is `.claude/reviews/F-280-design-codex-pass-1.md` in the canonical
worktree. This amendment is design evidence, not runtime acceptance.

## Normative source, transcribed

**The story's normative source is threefold.** The HLD supplies the rules the window values feed and the tier of the code that changes. The S46 review records supply the defect this story closes. cornerstone3D 5.8.2 supplies the floor behaviour. Each is transcribed below. There is no HLD section that specifies the folder viewer page's window ownership, and this plan does not pretend otherwise. That gap is named under "What the specification does not cover".

### HLD 15-lut-chain.md, section 18.2, the three VOI functions

Transcribed character by character from `docs/hld/15-lut-chain.md`, section 18.2. The page does not compute these, but every window setter in the census below sends exactly the parameters of one of them, and the gold values in the browser controls come from them.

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

With the rule the section attaches: "The differences between LINEAR and LINEAR_EXACT are a half and a one, and they are the single most commonly mis-ported detail in DICOM viewers. Copy these exactly." And the stage order, section 18's table: stage 2 VOI LUT is "Window centre/width with a function, or a VOI LUT Sequence". The section head's own words on the single copy, with its dash kept where it lives in the exempt source:

```text
Implement it once, in ocelli-pixel, and let the shader read the parameters — do not let a second copy of this logic appear anywhere.
```

The page honours this by never computing a window. It only chooses which parameters a request carries.

### HLD 15-lut-chain.md, section 18.3, the fixture that proves it

Transcribed from section 18.3. Soft-tissue CT window, centre 40, width 400, output range 0 to 255.

| Input (HU) | LINEAR | LINEAR_EXACT | Why this row |
|----|----|----|----|
| -160 | 0.000 | 1.594 | LINEAR boundary is c'-w'/2 = -160 exactly. The comparison is <=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| -60 | 63.910 | 63.750 | Mid-lower quarter. Catches sign and slope errors |

The browser controls in `tests/browser/window.mjs` already carry these as gold values (the header comment at window.mjs 11 to 17 derives 128 and 0, 236 and 94, 83 and 0 from PS3.3 C.11.2.1.2.1). New controls reuse the same gold, never new arithmetic.

### HLD 15-lut-chain.md, section 18.4, the performance rule the design must not break

"A window-level drag updates thirty-two bytes per frame. No texture is re-uploaded, and that is the concrete performance claim behind Figure 2." In this viewer the equivalent is the existing one-request-per-window rule. The consolidated entry point must not add a request per pointer move, and the live preview must stay one request in flight per viewport (`scheduleLive`'s `liveBusy`/`liveDirty` pair, page.html 5069 to 5094). A refactor that issues a trial fetch per drag frame would break the spirit of 18.4 and is rejected under Approach.

### HLD 07-concurrency-and-typescript.md, section 10, what stays TypeScript

Quoted verbatim from `docs/hld/07-concurrency-and-typescript.md`, section 10:

```text
- DOM, pointer, touch and wheel events; canvas lifecycle; ResizeObserver

- The SVG annotation drawing layer — DOM-native, and faster left there

- Tool interaction state machines; the geometry and hit-testing behind them is Rust, in ocelli-geom

- Framework bindings, DICOMweb fetch and authentication

- ONNX and SAM-backed AI tools, and the dcmjs bridge for TID 1500 structured reports
```

The window-change owner is a tool interaction state machine in the shell. This story is TypeScript, browser tests and one Rust test file. No Rust source file changes.

### HLD 23-performance-rules.md, section 26

"No allocation in the render loop." "One queue.submit() per frame." "Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload." "Batch pointer events into one command buffer per animation frame. Never cross the boundary per event." "Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer." The entry point changes no allocation site. Reset from an inverted view adds a preview request on a cache miss, as Compatibility declares.

### HLD 24-agent-code-standards.md, section 27.2

R2: "Tests derive from the spec or the oracle, never from reading the implementation." R3: "Every function doing pixel arithmetic needs a fixture test with hand-computed values, citing the DICOM section." This story writes no pixel arithmetic, so R3 binds through the existing gold values, not through a new fixture. R2 is why every new control's expected corner line and grey pair is written from the 18.3 derivation and the file's own window records, not from what the page currently draws.

### HLD B-parity-surface.md, the VOI row

"VOI LUT functions | 3 | LINEAR, LINEAR_EXACT, SAMPLED_SIGMOID". Measured from cornerstone3D v5.8.9 source, which is deviation D-11's wrong version number. The oracle pins 5.8.2. The page's `knownFunction` (page.html 7359) accepts LINEAR, LINEAR_EXACT and SIGMOID and defaults anything else to LINEAR. SAMPLED_SIGMOID is a cornerstone-side name this viewer does not offer. This story changes none of that. It is listed so the reviewer can see the row was checked, not missed.

### cornerstone3D 5.8.2, the floor behaviour for one window owner

Read at the pinned oracle's own copy, `/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/` and the core package beside it. This worktree has no `node_modules` (`ls tools/oracle` this session, no node_modules entry), so the canonical checkout was read.

- `tools/WindowLevelTool.js`, `mouseDragCallback` (lines 42 to 106): each drag callback reads the current VOI through `getViewportVOIProperties(viewport)` (line 48), which is `viewport.getProperties()` (line 211), computes `newRange`, and writes it back through `setViewportVOIProperties(viewport, { voiRange: newRange })` (line 94), which is `legacyViewport.setProperties(props)` (line 227). Then `viewport.render()`. The read of the current value at every event means the latest choice is always read from the one owner, the viewport's own properties. There is no async reply that can arrive late, because the setter is synchronous.
- `core/dist/esm/RenderingEngine/StackViewport.js`, `_getInitialVOIRange` (lines 1705 to 1712): when the viewport's own VOI was set through properties, `if (this.voiRange && this.voiUpdatedWithSetProperties) { return this.voiRange; }` returns it before the new image's own window is read. A chosen window is a property of the viewport and survives the next image.
- `synchronizers/callbacks/voiSyncCallback.js` (lines 2 to 18): the VOI synchronizer receives `range` in the event and writes `tViewport.setProperties({ voiRange: range })`. The synchronizer sends the numeric range and writes through the same one owner. (The numeric-range part is F-274's story. This story takes only the ownership shape.)
- The floor claim for F-280: in cornerstone every window mutation converges on `viewport.setProperties`, so a later writer cannot be overwritten by an earlier one. Ocelli's equivalent write is asynchronous, a `/preview` reply, so the owner needs an epoch the write is checked against. That epoch is the only Ocelli-specific addition, and everything else follows the floor.

### S46 review records, the defect and the folded findings

- `.claude/reviews/S46-sprint-pass-3.md` line 15, the pattern: "This is the third pass running to find the same class of defect in a new path: a late window reply overwriting a newer choice. Pass 1 found it in the pump, pass 2 in Reset, drag and link, and this pass in the region tool. Each repair was real and controlled. The root cause is that the viewer has several window setters and no single owner of the latest choice. A single window-change entry point is filed as a follow-up rather than refactored inside close-out." That follow-up is F-280.
- Pass 3 N3, line 31: "tile mode can paint twice in one pump iteration, harmless." Folds in.
- `.claude/reviews/S46-sprint-pass-5.md` N1, line 15: "`examples/folder-viewer/src/page.html` ensureSeriesWindow. A connection reset during the request makes the series per-image for the rest of the open, because only `dropCache` clears `seriesWindowRefused`. Documented and labelled `this image`, so nothing is quietly wrong. Carried into F-280."
- Pass 5 N6, line 25: "`page.html` refreshFrameWindows calls `paintTiles` without the series-window guard. It was added this sprint by F-213's review pass 2, b8ec548f, and runs only for frames with per-frame windows, which are not auto-eligible in practice. Carried into F-280."
- `docs/sprints/allocation.json`, the F-280 note, confirms all three fold-ins and the 1w estimate's provisional status. Read at the JSON path `$.stories` walk for `F-280` this session (grep -n "F-280" lands at line 6195).

## What the specification does not cover

`applyRegion` retains its image identity and viewIndex guard: its measured extent belongs to that image's pixels. Window choices themselves remain viewport-owned.

The HLD says nothing about the folder viewer page's window setters. Every decision in this list is made by this plan and by nothing else.

1. **The entry point's shape.** This plan keeps the existing `chooseWindow` as the one entry point and routes the bypassing setters through it, rather than introducing a new owner object. Reason: the structural rule in AGENTS.md forbids a construct that only forwards, and `chooseWindow` already owns the bump, the trial, the check and the propagate.
2. **The commit rule's exact terms.** D1's ruling: `windowChoice`, `loadToken` and no draft. The image-identity and viewIndex terms of today's `still()` (page.html 4830) are dropped, because the choice belongs to the viewport and the colour-kind and undrawable resets bump the choice. No HLD text covers any of this.
3. **Reset's split.** The geometric part needs no reply, the window part does. OQ1 closed as (a): the geometric resets apply at once, the window part commits through the entry point, a refused reset window leaves the last usable window shown and named in the sentence line, and the invert reset rides the window trial (S1). Reset alone clears window fields for an undrawable image. Scrolling preserves them.
4. **The series-window failure lifetime.** D5's ruling replaces the round-1 design: definite answers are sticky for the open, a transport failure retries once inside the job and is then sticky, and a series never moves from per-image to pooled mid-open. The N1 downgrade is the one retry, not an askable-again series.
5. **The pump and the series window as declared setters.** S5's ruling. Their draws are not choices. The census pin accounts for every window-field write outside the commit block.
6. **The residual mixed-tile case.** When a tile set's current image is itself the per-frame multiframe, the ruled guard passes, because a per-frame image is not auto-eligible, and `paintTiles` draws per tile. The same residual exists at 3104 and 3151 today. Whether a per-tile wanted check belongs inside `paintTiles` is not this story's decision and is not claimed as fixed. Stated rather than hidden.
7. **Which replies count as the latest choice for invert.** Invert is part of the cache key and of the request (`X-Ocelli-Invert`, page.html 3637), but its button (1727 to 1732) bumps no epoch. The plan keeps it that way and asserts only the composition: a preset trial held across an invert press ends with the preset window drawn inverted (AC13), and a copy carries no invert (AC17, D7).
8. **The remote fold's commit-block shape.** The fold routes the remote window choice through the entry point (round-2 ruling D1). What the commit block does on a remote viewport is derived from F-202's own rule that `showIndex` and `commitLabels` never run for a remote frame: the four fields are written and nothing local is drawn. The exact block is re-read on F-202's landed base, because the routing table's dispatch shapes are that plan's and this story does not redesign them. What this story adds is the epoch, the commit rule, the census entry and AC19.
9. **The N3 double-paint mechanism.** Not re-derived from the tree in this session. The three paint sites and their guards are verified. AC15 reproduces the count first and only then selects the rule (OQ4).

## Problem and reproducer

**The class.** A window request is in flight. A newer window choice commits. The late reply arrives and paints its window over the newer one, or leaves state that names a window the screen does not show. S46 found it three times in three paths and repaired each locally. The repairs are the bumps and checks this census lists. The defect is structural: nothing stops the next setter from hand-rolling its own guard wrong, which is how pass 3's D1 landed in the same sprint as pass 1's D3, one function over.

**Reproducer for the folded N1 finding.** Command: `node examples/folder-viewer/tests/browser/auto.mjs`, whose main runs the failed case at auto.mjs 878 as `observeTilesBeforeSeriesWindow(url, chromium, folder, false, true)` and asserts it through `failedSeriesWindowTileProblems` (line 628, called at 909). Its assertion at line 632 says the current designed behaviour out loud: "a failed request is a refusal for this open and was asked 1 times instead of once". Expected after F-280: the tiles paint per-image after the failure, one retry happened inside the job first, and no further ask happens for the open. Current behaviour: one failed `POST /series-window` marks the series in `seriesWindowRefused` (page.html 3288) and only `dropCache` (3234) clears it.

**Reproducer for the folded N6 finding.** An enhanced multiframe whose top level stores no window and whose per-frame lists are pending, in tile mode, as a later tile of a series whose other images are auto-eligible and still waiting for the series window: `refreshFrameWindows`'s repaint at page.html 4888 calls `paintTiles(vp)` with no `!seriesWindowWanted(vp, currentImage(vp))` term, while the other two sites (3104 and 3151) both carry it. Current behaviour: tiles can paint at per-image windows while the series window is on its way, the exact thing F-227's rule and pass 1's D2 forbid. Verified by reading the three sites this session.

**Reproducer for the class, on today's tree.** Hold a drag commit's own `/preview` reply with a Playwright route, press a number key for a preset, release the route. The preset commits and paints. The drag's reply arrives at the pump and is dropped by `moved()` (3141 to 3142) only because the cache key changed. The state was already written at 5330 to 5338 before the reply, so on an aborted reply instead of a released one the page keeps `overrideWindow` naming the drag window while the screen shows the preset window and the corner names neither consistently. The same shape exists at `resetView` and `copyWindow`. The entry point makes the state write wait for the reply, so the refusal path and the ordering path are the same mechanism.

**Why this is a story.** The S46 whole-sprint review found the same defect in three setters across three passes, filed this story, and the operator allocated it to S48. The three folded findings are recorded in the allocation note. This is review hygiene turned into structure, not a new feature.

## Scope, API and compatibility

**In scope.**

1. Route the drag commit (page.html 5329 to 5344), `resetView`'s window part (4639 to 4655) and `copyWindow`'s per-target commit (7821 to 7843) through `chooseWindow`. `chooseWindow` keeps its signature, `chooseWindow(vp, next, options)` with `options.propagate`, and gains no parameter beyond the `repaint` option of item 2 and the capture of item 4. `copyWindow` calls it with `propagate: false` per target so the copy cannot recurse. `resetView` calls it with `{ index: 0 }` for the window part and keeps its geometric resets, its invert reset, its declared draft clear, its own `showIndex` and `copyZoom`, which now runs before the commit (S1).
2. The drag commit stops writing `vp.overrideWindow` directly. At pointerup the page captures the draft's values, clears `vp.draftWindow` (a declared write, D9's list), and the window travels as `chooseWindow(vp, { override: { center, width, fn, from: "manual" } }, { repaint: true })`. The `repaint` option is the drag-path discriminator (S2, round-2 smell 2): the entry point repaints a refusal that is still the latest choice from `takeGrey` only when the option is present, skipped on a cache miss. The entry point's commit block already clears the draft again, updates the corner and clears the notice. The live preview during the drag is unchanged and stays uncached (`requestGrey` is called directly, not `fetchGrey`).
3. `applyRegion` keeps its pre-bump at 4958. The extent fetch must invalidate any trial in flight the moment the region drag ends, before the extent arrives. The entry point's own bump then guards the commit. Two bumps, one per await, and each `still()` compares against its own capture. F-279's colour arm lands first and commits through the same call.
4. `copyWindow`'s routed body writes no window field. Its guards stay before the per-target call: colour-kind match, `presetOffered`, drawable, F-202's `remoteDisplayed` skip, and a new `signalDisplayed` skip beside it (round-2 smell 3), pinned by the census. The source's active cell is the gesture-time capture (round-2 ruling D10): `chooseWindow` captures `wasActive` before its first await and the commit calls `copyWindow(vp, wasActive)`, whose guard becomes `copyWindow(source, wasActive = source.cell === activeCell)`, so a focus change between gesture and reply cannot drop the copy. The routed copies carry only the window (D7). F-274's landed body supplies the per-branch shapes, and its unknown-function skip makes no `chooseWindow` call for that target: when the record names no pair, the target is skipped, not asked.
5. `ensureSeriesWindow` and `askSeriesWindow` under D5: the definite answers stay sticky (the 400 `window` at serve.rs 2405 to 2409, a 400 with any other error code, the gone-exhausted 410 at page.html 3344, a malformed body), a rejected fetch or a non-busy 5xx retries once inside the job and is then sticky, and the catch keeps `seriesWindowRefused.add`. The comment at 3275 to 3277 is rewritten to state the retry and the stickiness. No tagged result, no new pump arm, no change to `seriesWindowWanted`.
6. `refreshFrameWindows`'s tile paint at 4888 gains `!seriesWindowWanted(vp, currentImage(vp))`, matching 3104 and 3151.
7. The remote fold (round-2 ruling D1). The routing table's window entries for a `vp.remoteDisplayed` viewport become entry-point trials: the choice enters `chooseWindow`, which bumps the epoch, captures the trial and dispatches the remote command instead of fetching a local grey, and commits at dispatch. The per-frame flush rejects any pending batch whose captured choice epoch has been superseded. The commit block writes the four fields and paints nothing locally, per F-202's own rule. F-202's own late-request guard is superseded by the entry point's epoch. The dispatch and redraw mechanics stay F-202's landed shape and are not redesigned here.
8. The N3 probe and rule land last, after the AC15 control reproduces the count (S7). The probe is the control's own init script, so the page carries no test-only code.
9. The declared-setter census and the rewritten pins land in `tests/preview.rs` (D4): the pins at lines 493, 9365 and 9377, the reset pin at 9438 to 9439, and the F-214 amendment 5 needle at 929 are rewritten to the routed shape, and the new census test counts the four window-field assignments across the declared functions of D9's list.

**The pump and the series window, declared setters (S5).** The story row reads "every folder viewer window setter, the pump, a preset, a drag, Reset, a linked copy, the region window and the series window, goes through one window change entry point". The lead ruled that declaring the pump and the series window as setters under the census meets the story rather than routing their draws. Proposed backlog row wording for the coordinator, offered verbatim so it can be filed without rework: "F-280 amendment: the pump and the series window are declared window setters under F-280's census pin rather than routed callers, because the pump's draw is not a choice and the series window is a pooled answer with its own shared job. Every choice setter routes through the entry point, and the remote window setter folds into it."

**Explicit non-goals.**

- No change to `POST /preview`, `POST /series-window`, `POST /region` or `POST /inspect` requests or replies. The wire format is untouched. Verified: `requestGrey`'s headers (page.html 3636 to 3651) and serve.rs's routes are already what the entry point needs.
- No change to window arithmetic anywhere. The LUT chain is in `ocelli-pixel` and is not touched.
- F-274's numeric window link is F-274's landed change. The round-1 sentence that `copyWindow` "keeps sending the file window index" is false after F-274 and is withdrawn: `copyWindow` sends the source's numbers and function through `fileWindowNumbers` (F-274 plan, "The new `copyWindow` and `fileWindowNumbers`, in full", found by `grep -n "No invert travels"`), and this story changes who commits the copy, not what is copied.
- F-275's changed-file rule is F-275's landed change. This story keeps the discard loop working and moves no map token.
- The remote command packing, the decode and render workers and the redraw mechanics stay F-202's. This story moves where the remote choice is recorded and committed, not how commands travel.
- No new epoch field. `vp.windowChoice` stays the only choice epoch. `vp.loadToken`, `vp.liveToken`, `vp.tileToken` and `cacheGeneration` keep their existing jobs.
- No new deviation. No D-NN row is needed.

**Defaults and refusal policy.** The refusal policy is the one comment at page.html 4808 to 4813 already states, now applied to every choice setter: a refused window change leaves the state and the shown image alone and names the refusal in the sentence line via `setWindowNotice` (2462), guarded by `vp.cell === activeCell` (D6). The one exception is the live draft, which paints no state at all and vanishes with the drag.

**Compatibility.** On a cache hit Reset paints the old window uninverted at the reset geometry at once, before the reset window commits. On a cache miss Reset adds one `/preview`: the render's request for that state is sent and its reply is not drawn, because the render yields to the reset's trial, unless the trial ends without a commit, when the owed draw paints it.  No public signature changes. `@ocelli/core` is untouched. The preferences document is untouched. On the happy path the end state is identical to today. Three transients change and are declared: a direct writer's corner updates at the reply rather than the gesture (S3), a choice held across an image move now commits onto the new image where today it is dropped (D1), and the linked copy lands one round-trip later than today because it fires at the commit (S3). A fourth transient is visible to another story's display and is declared here: F-248's histogram band reads `dragWindow()` (page.html 7364 to 7375), which returns the draft first, so the band shows the drag's draft and the pre-reply window too. That story's own display rules govern it. Declared so the transient is not read as a defect in the entry point. The observable differences on refusal paths are the ones AC5, AC6 and AC12 assert, which today disagree with themselves.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `chooseRow` (4799), number keys via `onKey` 6875 | `chooseWindow` (4814) | The active viewport's row list from `windowRows` (4712). Disabled rows do nothing, so on a colour image no preset or file row fires (D5). F-202's field check ahead of the body | The corner word and greys at the chosen row, PS3.3 C.11.2.1.2.1 gold |
| `applyRegion` (4955) | `fetchRegion` then `chooseWindow` (4981) | Region extent from `POST /region` through the local process, then the numeric override. F-279's colour arm uses the same route | Corner names `region`, greys from `windowRegion`'s least and greatest |
| Stored default, `loadSeries` (2894 to 2903) | `chooseWindow` with `propagate: false` | F-205's eligibility evaluated once per load, the first-paint hold under this load's token | First paint is the preset on commit, the file window on refusal |
| Drag commit, `onPointerUp` wl (5329) | `chooseWindow` (routed, `repaint: true`) | The drag's rounded centre and width (5264 to 5268), `fn` from `originFn`, the draft cleared before the call (declared) | Corner names `manual` only when the reply committed it |
| `resetView` (4639), Reset button 1723, Shift R 6888 | `chooseWindow` with `{ index: 0 }` (routed) | Geometric resets apply at once with the invert reset and the declared draft clear, the window part waits for its reply, `copyZoom` runs first. An undrawable image is cleared by Reset's own guarded reset before the routed call returns false | Corner returns to the file's first usable window |
| `copyWindow` (7821), from every commit with `propagate` true | `chooseWindow` per target with `propagate: false` (routed) | Colour-kind must match, presets only where offered, the remote and signal skips, `fileWindowNumbers` supplies the pair and function, the gesture-time captured active cell (D10), invert and geometry not copied, a record that names no pair sends nothing | Each target's own request at its own key, the latest choice wins on the target |
| A remote viewport's window entries | `chooseWindow` with the remote trial (D1) | The choice commits at dispatch. The pending frame batch checks the captured epoch at flush. No receipt is introduced. `showIndex` and the local draw never run | The remote frame redraws to the committed choice, AC19 |
| `pumpMain` (3122) | `fetchGrey` (3576) over `POST /preview` | Declared setter. Not a choice. Its `moved()` check (3141) already drops a reply whose key moved | The frame at the current key, the label at the same state |
| `scheduleLive` (5069) | `requestGrey` directly, uncached | Declared setter. One in flight (5070 to 5072), `liveDirty` re-arms (5093) | The final draft painted after the pointer stops, AC10 |
| `ensureSeriesWindow` (3278) | `askSeriesWindow` (3335) over `POST /series-window` | Declared setter. One shared job per series per open, the outcome the joined waiters see (3280 to 3281). D5: definite answers sticky, one retry for a transport failure | Series window applied through the pump's wait, tiles painted once the wait ends |
| `refreshFrameWindows` (4857) | `postInspect` over `POST /inspect` | Per-frame window lists for multiframes. The 4888 repaint respects the series-window wait | Frame rows replace the scan's list, tiles repaint under their own keys |
| Invert button (1727) | `showIndex` (3047), then the pump | No epoch bump. Invert is in the cache key (3225) and the request (3637) | Inverted greys of the current window, AC13's composition |
| `schedulePrefetch` (3732) | `requestGrey`, cached only | Never paints. Skipped entirely while the series window is wanted (3737) | Warm cache for the offsets the viewport scrolls toward |
| A viewport with `vp.signalDisplayed` | F-265's named refusals | `chooseWindow` is not reached, `copyWindow` skips the target (round-2 smell 3) | The waveform path's own output, unchanged here |

Units, rounding and selection ownership are unchanged: centres and widths stay the strings and numbers the page already sends, the drag keeps its `Math.round(v * 100) / 100` at 5265 to 5266, and the local process keeps the arithmetic. State transitions are owned per viewport record, except the series window, which is per series per open.

## State transitions and invariants

`vp.lastDrawableColour` is null at viewport creation and series replacement.
Only a drawable `showIndex` destination updates it. Compare that retained
kind before clearing a choice on a genuine mono/colour transition. The
preset-offered clear likewise runs only for a drawable destination.
An undrawable destination changes neither field nor window, and bumps the
choice epoch to reject in-flight work. Reset on that destination clears the
window explicitly. Add a browser arm with RGB colour -> F-279's undrawable
RGB/Spp1 fixture -> RGB colour: window fields and invert survive ordinary
scroll in both directions. Add mono -> undrawable -> mono as the same-kind recovery control,
then mono -> undrawable -> colour as the genuine
kind-change control, and Reset on the unreadable frame as the clearing
control. Include the new field in the D9 census and viewport reset pins.


| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| `chooseWindow`, viewport at any window state | A preset token, a file window index, the auto row, an override, or a remote trial | `windowChoice` bumped, `wasActive` captured, the trial fetched under its own cache key or dispatched remotely, on `still()` the four window fields committed and `showIndex` re-issued unless the viewport is remote | A failed fetch or a superseded choice leaves `overrideWindow`, `activePreset`, `windowIndex`, `draftWindow` and the shown image untouched, the refusal in the sentence line of the active cell only. A refusal that is still latest repaints the drag path from `takeGrey` under the `repaint` option, skipped on a miss |
| Drag commit, `draftWindow` set by the drag | Pointer up on the W/L tool | The draft clears (declared), the override is asked for under its own key, committed on the reply, then `copyWindow` on the captured active cell | A refused reply restores the pre-drag window on screen and in state and names the refusal. A superseding choice during the reply drops the drag entirely |
| `resetView`, any state | Reset button or Shift R | Zoom, pan, rotation, flips and invert reset at once, `copyZoom` runs, the window part is asked for as `{ index: 0 }`. A Reset during a live drag clears the draft as a declared reset, so the reset's own trial can commit once no newer drag exists | A refused reset window keeps the current window on screen and in state, the geometric resets stay applied |
| `copyWindow`, source committed | Every shown target of a matching colour kind | Each target's own `chooseWindow` with `propagate: false`, carrying only the window, on the gesture-time captured active cell | A target that cannot take the change keeps its own window entirely, as the skips do today. A target the record cannot name a pair for is sent nothing (F-274's skip). A target the user inverted keeps its invert |
| `applyRegion`, region dragged | The extent reply | The extent is checked `still()`, then the numeric override enters `chooseWindow` | A superseding choice during the extent fetch drops the region (pass 3 D1's repair, kept) |
| `ensureSeriesWindow`, series window wanted | The shared job resolves | `seriesWindows` gains the entry, or a definite answer marks `seriesWindowRefused`, and the waiting viewports draw | A transport failure retries once inside the job, then marks the refusal. A reader choice (`overrideWindow`, `activePreset`, `draftWindow`) makes `seriesWindowWanted` false and the series header empty, so the reply can never overwrite it |
| `refreshFrameWindows`, frame list pending | The `/inspect` reply | `image.frameWindows` set, every showing viewport re-issues under its new key, the repaint guarded | A failure sets `frameWindowsFailed`, which disables the file rows at 4728, and the scan's list keeps serving |
| `scheduleLive`, draft moving | A pointer move | One request for the newest draft, re-armed by `liveDirty` | A superseded request is replaced by the re-arm. An error is swallowed, the drag continues. No stale-draft equality check (D2) |
| `showIndex`, image changes kind or is undrawable | ArrowDown or a load onto such an image | A colour-kind change clears the fields and bumps the epoch. An undrawable image bumps only the epoch and retains the reader's window | A trial whose epoch no longer matches is dropped, its grey stays cached for the state it was asked under |

Invariants that span consumers:

- **One choice epoch per viewport.** `vp.windowChoice` is bumped by the entry point before every await and compared by every commit, remote trials included. **No choice commits outside the entry point.** Every window-field write outside the commit block is one of D9's declared resets, tied to a loadToken or image change, and the census pin counts them.
- **Never two windows.** F-227's rule, stated in the page's own comment at 3145 to 3148: a series waiting for its window is drawn only once it has it. Every tile paint site carries the `!seriesWindowWanted` guard, including 4888.
- **The first-paint hold.** F-205's hold (page.html `paintHold`, set at 2894, released by the stored-default trial's own `finally` at 2903 and by `releasePaintHold` at 2934) spans every paint site the F-205 plan lists under its first-paint-hold section (`grep -n "The first-paint hold, specified" .claude/plans/F-205-design.md`). The entry-point routing keeps `paintHold` and `releasePaintHold` untouched, and AC14 asserts the hold survives.
- **The shown window is the drawn window.** `applyGrey` (3189) records what the process used. After this story, no committed path leaves state naming a window the screen does not show, and the one transient where the screen briefly shows a refused drag's last live paint is the S2 miss case, healed at the next draw.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| A viewport's window choice | `chooseWindow`, the only writer, remote trials included | `vp.windowChoice`, bumped per attempt, distinct from `vp.loadToken` | Local: the successful trial reply passing `still()`, then the four field writes. Remote: successful dispatch, with the epoch checked again at frame flush | A refusal leaves the last usable window. An identical repeated request is a fresh attempt at a new epoch, not a no-op claim. The cache (`fetchGrey` 3576) makes an identical repeat cheap, not absent |
| The shown grey | `applyGrey` from the pump or a trial commit | The cache key at 3220, which encodes file serial, frame, window and invert | `drawGrey` (3865) assigning `vp.grey`, the only assignment per the F-204 comment at 3874 | A refused request never calls `drawGrey`. F-205's hold keeps `drawGrey` unreachable while set |
| The live draft paint | `scheduleLive` | `vp.liveToken` plus the re-arm | `drawGrey` inside the guard at 5082, the draw at 5084 | A superseded draft is replaced by the re-arm, never painted over. Failure is swallowed, the drag keeps its last good paint |
| The series window answer | `ensureSeriesWindow`'s shared job | `cacheGeneration` at 3282, per series key | `seriesWindows.set` (3285) or the sticky decision refusal (3286) | A transport failure retries once inside the job, then records nothing new and marks the refusal (3288). A duplicate request joins the pending job (3280 to 3281) and sees the same outcome |
| A frame's window list | `refreshFrameWindows` | `image.frameWindowsAsked`, once per image per open | `image.frameWindows` at 4872 | Abort resets the flag (4878), a failure sets `frameWindowsFailed` and keeps the scan's list |
| The browser routes the controls hold | Playwright `page.route` in the control | The control's own gate promise | `route.continue()` after the release | A control that never holds fails its own wait with a timeout, not a silent pass |

The browser and network setters are the side effects before the commit point. The page holds no state back for them beyond what the tables say. An identical repeated request (the same window twice) goes to the cache and returns the same grey, so the second commit is observationally a no-op without being assumed one. A cached or settled grey's validity inputs are the cache key's own: file serial, frame, the window the view names, the preset or series header, and the invert flag (3220 to 3226). A refused request must not replace the last usable mode, and the valid draw, refused request, valid retry sequence is AC12's control.

## Numbered acceptance inventory

Every row's test is a real browser control unless marked. Gold values come from the 18.3 derivation already written in tests/browser/window.mjs lines 11 to 17, never from the page's current output. The folder for every control is the synthetic CT and MR pair `writePair` writes (auto.mjs 266) or window.mjs's own folder, which carries no patient attributes and is deleted after the run. Each new row states its RED on the old source and GREEN on the repaired one, per arm where the row has arms (N5).

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | The pump's own request held, a newer window choice lands, release. The newer window paints. The held reply is dropped | Existing `observeHeldLoad` (window.mjs 734, problems 774): the held slice's WINDOW1 reply must not paint under the Bone label, greys 83 and 0 | A pump that paints a reply whose cache key moved, pass 1 D1's original defect | browser, existing control, `bin/ocelli.sh gate viewer-browser` |
| AC2 | Preset A's trial held, preset B chosen, A released. B is shown, A's reply is dropped | Existing `observeOutOfOrderPresets` (window.mjs 567) | `chooseWindow` committing whichever trial resolves, pass 1 D3's original defect | browser, existing control |
| AC3 | The region extent held, a preset chosen, the extent released. The preset wins, the region's trial is dropped. The colour arm for F-279's landed colour region: the colour extent held, the newer choice is a second, unheld region drag or a Reset, released, and the newer choice wins (S8, D5, because every preset row is disabled on a colour image, 4712 to 4717, and `chooseRow` returns on a disabled row) | Existing `observeHeldRegionThenPreset` (window.mjs 854, problems 893): the corner is `WW 1500  WL 300  Bone`. The colour arm is a new control in colour.mjs beside F-279's colour controls, the same shape on the `rgb-region` fixture | An `applyRegion` whose `still()` ignores `windowChoice`, pass 3 D1's original defect | browser, existing control plus new colour control, library build present, skipped with its sentence when absent (window.mjs 893 to 897) |
| AC4 | The drag commit's own preview held, a preset chosen, released. The preset wins. The drag's reply never paints | New control `observeHeldDragThenPreset` in window.mjs: a first W/L drag settles. A second small W/L drag: mouse.down and the moves, a wait until `!activeViewport().liveBusy && !activeViewport().liveDirty` and the settle (D4), then the route arms, then mouse.up, and the control asserts held === 1, so the hold caught the commit's request and not a live preview request, which sends the same window headers (3639 to 3641). A number key chooses a preset, release. The preset corner and greys stand. Precondition (D8): the second drag ends at a window the page has not drawn, so its commit request is issued and not a `fetchGrey` hit | The drag's own reply painting over a newer choice. A control that arms during the moves and holds a live request is rejected by the held count. GREEN on both sources, a regression pin for ordering. AC12 supplies the semantic RED for the direct write | browser, new control |
| AC5 | The reset window's own reply held, a preset chosen, released. The preset wins. The reset's reply never paints. The control's aborted-reply variant: the reset's reply refused. The pre-reset window stays on screen and in state, no fault, the sentence names the refusal | New control `observeHeldResetThenPreset` in window.mjs, mirror of `observeHeldPresetThenReset` (619) which already holds the preset and asserts Reset wins. The held request is the first header-less preview after the click. The control calls `page.evaluate(() => dropCache())` before Reset, because the initial load's `schedulePrefetch` warms neighbour slices at the file window (3732 to 3755) and would make the reset's trial a hit (D6), and asserts held === 1. Precondition (D8): before Reset, press a preset key and ArrowDown, so the current slice was never drawn at the file window and the reset's trial is a cache miss | The ordering half rejects a reset that paints its reply over a newer choice. The aborted half rejects `resetView`'s state write before the reply, which leaves the state naming the reset window after the aborted current-frame request. Match file and frame explicitly: an aborted neighbour prefetch is swallowed at 3755 and does not establish this RED. RED on the old source in the aborted half, GREEN after | browser, new control |
| AC6 | A linked target's window reply held, the source commits a newer window, released. The target shows the newer window. The control's aborted-reply variant: the target's only copied reply refused. The target keeps its own window, corner and greys, and the source's sentence is untouched (D6, the notice guard) | New control `observeHeldLinkTargetThenNewer` in window.mjs: two viewports, Link menu synced window on through `#link` and `#link-window` (page.html 804, 829), the target's request held by its `X-Ocelli-File` header, a second window committed in the source, release. Then the same shape with the route aborting instead of releasing. Precondition (D8): the copied key must be a miss on the target, arranged by the fixture's distinct pairs | The ordering half rejects a first copied window painting over a newer one. The aborted half rejects `copyWindow`'s per-target state write before the reply, which today leaves the target's state naming a window the screen does not show. RED on the old source in the aborted half | browser, new control |
| AC7 | The stored default's trial held, a reader's number key during the hold, the reader's request settled, then the paint hold released. The reader's window is the first and only paint of that series | New case in preferences.mjs beside the existing hold case at 1276: hold the trial's preset reply, press a number key, wait until the reader's own request has settled (D4's arm-after-settle discipline applied to the hold), then release the paint hold, assert the reader's corner, one paint. Precondition (D8): the reader's preset differs from the stored default, so the reader's own draw is a distinct key | A trial that commits over a reader choice, or a hold that swallows the reader's own draw. GREEN on both sources, a regression pin for the existing latest-reader-choice rule | browser, new case in the existing control file |
| AC8 | A series switch during a series-window wait. Each series' tiles paint once its own window answers, never before | Existing `observeSeriesSwitchDuringWait` (auto.mjs 566, problems 614) and `observeTilesBeforeSeriesWindow` (auto.mjs 494, problems 640) | A tile paint before the series window is stored, pass 1 D2's original defect | browser, existing controls |
| AC9 | Series-window failure stays sticky for the open: rejected fetch via `route.abort` asks exactly twice, fulfilled 400 with `X-Ocelli-Error: window` exactly once, fulfilled non-busy 500 exactly twice. Later ArrowDown never asks again, tiles use per-image windows | Update the existing abort arm in auto.mjs 500 to 505, and add separately fulfilled 400 and 500 arms. Count all requests in each | Abort and 500 are RED on old source at one ask, GREEN after at two. 400 is GREEN on both at one | browser |
| AC10 | After the pointer stops, the last live paint names the final draft | New control `observeFinalLivePaint` in window.mjs: the drag pixels are fixed client deltas, plus 50 in x and minus 40 in y, from the settled file window, origin 40 and 400 so speed is 2, giving the final draft pair centre 120 and width 500, written in the control's comment from the page's own mapping (5262 to 5266), with the greys derived under PS3.3 C.11.2.1.2.1, c' 119.5 and w' 499, HU 40 draws 87 and HU -800 clamps to 0. The probe records the two fixture columns' bytes from each `putImageData`, and the last record is the final draft's pair | A live path whose last paint names an older draft, for example a re-arm that drops the newest draft. GREEN on old and new source alike, this row pins the D2 guarantee the dropped check would have broken | browser, new control |
| AC11 | A tile-mode viewport whose current image is auto-eligible and whose later tile is a per-frame multiframe with pending frame lists. No tile paints while the series window is wanted, including the repaint `refreshFrameWindows` triggers | New control `observeFrameListTilesRespectSeriesWindow` in auto.mjs, importing `enhanced` and `item` from window.mjs (auto.mjs already imports across suites, from aspect.mjs at line 55, and `item` is exported by this story). The fixture is one series: plain no-window CT slices written by auto.mjs's `slice` with no window argument (auto.mjs 180 to 212) into the series uid and number `enhanced` carries, plus the `enhanced` multiframe with per-frame windows and no top-level window (the `writeTiles` shape, window.mjs 325 to 328). Give the plain slice instance number 1 and the multiframe number 2. Hold `/series-window` from page start, ArrowDown to multiframe frame 1 with `/inspect` held, ArrowUp back to the plain slice, then Shift+G, so the multiframe sits later inside `tileImages`' forward-only four-image window, releases `/inspect` first, and asserts the tile paint probe counts zero paints while `/series-window` is held, then releases it and the tiles paint once at the pooled window | The unguarded `paintTiles` at 4888, pass 5 N6. RED on the old source, GREEN after | browser, new control |
| AC12 | A window change whose reply is refused leaves the state and the shown image alone and names the refusal in the sentence line. Asserted on the drag path, the path that today violates it. After the refused reply the viewport is repainted from its committed state from `takeGrey`, so the pre-drag window is back on screen | New control `observeRefusedDragCommit` in window.mjs: a first W/L drag settles so the pre-drag grey is cached. A second small W/L drag arms its route after the live settles (D4) and aborts the commit request, held === 1 asserted. The corner keeps the pre-drag window, the sentence line names the refusal in the active cell, the greys return to the pre-drag values under the `repaint` option, then a valid retry draws the drag window | The direct state write before the reply, which leaves state naming a window the screen does not show, or a repaint on every refusal hit, which the option's absence on the other paths refuses. RED on the old source, GREEN after | browser, new control |
| AC13 | A preset trial held across an invert press ends with the preset window drawn inverted. The trial is not dropped, the commit does not leave the uninverted paint. GREEN on the old source and after (D8): today's `still()` (4830) has no invert term and the invert handler (1727 to 1732) bumps no epoch, so the row is a regression pin for the composition | New control `observeInvertDuringHeldTrial` in window.mjs: hold the Bone preset reply on a slice never drawn before (D8), press `i`, release, assert the `Bone` corner word and the inverted gold greys derived under N3: the unrounded LINEAR y of the Bone window, centre 300 width 1500, is 83.356 at HU 40 and clamps to 0.000 at HU -800, INVERSE of PS3.3 C.11.6 maps through 255 minus y and `display_index` addresses the largest n with n <= y' + 0.5, giving 172 and 255, the same values the viewer's own display-byte-first order gives | A still() that rejects on invert change, dropping the user's preset, or a commit that leaves the trial's captured invert painted. GREEN on both sources, the row pins against regression | browser, new control |
| AC14 | F-205's first-paint hold survives the routing: no paint for the held series until the trial settles, the first label is the preset | Existing hold, cache-hit and superseding-load cases in preferences.mjs from 1276 onward, run unchanged | An entry-point refactor that repaints during the hold or releases it early | browser, existing cases as regression |
| AC15 | One logical draw of a tile-mode viewport paints a given tile set once. The S7 trigger is probed first: the tile paint after the wait at 3151 together with a 3104 or 4888 paint after the series window lands. Pass 3 N3's count, reproduced before any rule is chosen | A per-tile counting probe in the new control's own `addInitScript`, extending the `PAINT_PROBE` pattern (preferences.mjs 290 to 306 counts one total `__tilePaints`) with a count per `data-tile` canvas, asserted in a new auto.mjs case: after one settled draw of an unchanged tile set, the count per tile is one, not two. If the double paint does not reproduce, the row stands as the regression pin at count one and N3 closes as option (c) | The current code, whose count the review recorded as two. The implementer first reproduces the count with the probe, then applies the smallest rule that makes it one | browser, new control, probe in the control's init script |
| AC16 | A held preset trial or a held drag commit, then ArrowDown, then release. The new slice shows the chosen window, corner and gold greys at the new slice. Two arms with their own results. The preset arm: a preset reply held, ArrowDown, release, the new slice at the preset, corner and greys 83 and 0 (key 3, Bone). RED on the old source, where `still()`'s viewIndex term (4830) drops the choice, GREEN after. The drag arm: fixed client deltas of plus 50 in x and minus 40 in y from the settled file window, origin 40 and 400 so speed is 2, pair centre 120 and width 500 derived in the comment with greys 87 and 0 under C.11.2.1.2.1, armed after the live settles per D4 with held === 1, ArrowDown, release, the new slice at the dragged pair. GREEN on the old source, where the direct write commits at the gesture and survives the move, stated as a pin, and GREEN after | New control `observeHeldChoiceAcrossSlice` in window.mjs, both arms | A `still()` that keeps the image-identity or viewIndex term, dropping the choice on an image move, today's behaviour at 4830, rejects the preset arm. The drag arm pins the same invariant on the routed path | browser, new control |
| AC17 | A linked copy carries no invert and no other non-window state. A target the user inverted keeps its invert through any copy, and a sibling's extra state travels inside `next` and commits with the window or not at all | New control `observeCopyKeepsTargetInvert` in window.mjs: the target's invert is pressed by hand, a window is committed in the source, the target's invert state and greys keep the user's invert under the copied window, asserted against the 18.3 gold inverted per N3 | A copy that writes the target's invert or commits non-window state beside the window. GREEN on the old source for invert (today's copy already carries none), the row pins D7 against regression | browser, new control |
| AC18 | The page contract rewritten to the routed shape. `copyWindow` contains the per-target `chooseWindow` call with `propagate: false`, contains no `vp.windowIndex = index;`, contains no direct four-field write, carries the captured-active-cell parameter beside its guard, and contains the `signalDisplayed` skip beside F-202's `remoteDisplayed` skip. `fileWindowNumbers` contains `seriesWindows.get(image.seriesKey)`. `resetView` contains the routed window call, no direct `copyWindow(vp);`, only the undrawable-guarded four-field clear and the declared draft clear. `onPointerUp`'s wl arm contains the draft capture, the declared clear and the `chooseWindow` override call, and no direct override write. The F-214 amendment 5 needle at preview.rs 929 is rewritten to the routed shape, keeping its intent that a drag commit clears the preset and the index through the override commit. The census: each of the four window-field assignments appears in exactly the declared functions of the D9 list, and the remote fold adds no write outside the commit block. F-274's AC12 pin at tests/preview.rs 9438 to 9439 is rewritten to this in the same change, and F-274's AC10 and AC16 drawn-function mutation is retired with its replacement stated in Verification | `preview.rs` `the_page_offers_a_folder_picker` line 493, the amendment 5 needle at 929, `the_page_draws_a_series_at_its_automatic_window` 9365, 9377 and 9438 to 9439, the F-205 propagation pin at 1097 rewritten to `if (propagate) copyWindow(vp, wasActive);`, and the new census test asserting `resetViewports` retains `Object.assign(vp, fresh)` beside its loadToken bump | The index copy returning, a direct writer surviving outside the declared resets, an undeclared window-field write, a copy whose guard reads the live active cell, or a missing signal skip | implementation, `cargo test -p ocelli-folder-viewer --test preview` |
| AC19 | A remote command batch held before frame flush is superseded by a newer choice on the same viewport. Releasing the flush drops the older batch. The page's committed state and final canvas show the newer choice | `worker.mjs` wraps the outbound frame flush with an init-script gate, captures each batch epoch and records dispatched batches. Use two distinct numeric windows on a nonconstant image and assert the older batch never dispatches. No worker receipt exists | A stale batch flushed after a newer choice, or adding an acknowledgement outside F-202's protocol. Regression pin on the F-202 landing base, then after the fold | integrated browser |
| AC20 | A drag in A whose commit reply is held, a click on B before the reply lands, the reply released. A commits, and B's copied request carries A's window pair and function, so the other linked targets carry A's window | New control `observeCopySurvivesFocusChange` in window.mjs: two viewports, the window link on, a small W/L drag in A armed after its live settles per D4 and held, a click on B, the release, then B's next request headers asserted against A's committed pair and function | The commit reading the live active cell (copyWindow's guard at 7822), which drops the copy on the focus change. RED on the routed shape without the capture, GREEN with it. GREEN on today's tree, where the copy fires at the gesture before any reply can be delayed, stated as a pin against the routing's own regression | browser, new control |

Row AC3's region control degrades on a missing library build exactly as the existing region control does: it returns `served: false` and its problems function returns empty (window.mjs 893 to 897). No other row needs the library build.

For AC4, AC5, AC12, AC16 and AC20, each held route matches both the current slice's `X-Ocelli-File` id, recorded from its earlier request, and its exact `X-Ocelli-Frame`. Count every match. A neighbour prefetch is never accepted as the held current-frame request. AC4, AC7 and AC3's colour arm are GREEN on both sources and are regression pins.

## Approach

The smallest implementation in terms of what exists.

1. `chooseWindow` stays the entry point. It gains the `repaint` option and the `wasActive` capture and no other parameter. Its comment block at 4808 to 4813 becomes the page's stated rule for every choice setter. `still()` becomes `token === vp.loadToken && choice === (vp.windowChoice || 0) && !vp.draftWindow` (D1).
2. The drag commit at 5329 to 5344 is replaced by capturing the draft's values, clearing `vp.draftWindow` (declared), and calling `chooseWindow(vp, { override: { center: captured.center, width: captured.width, fn: captured.fn, from: "manual" } }, { repaint: true })`. The entry point's commit block already does the draft clear, the `windowNotice = ""` and the corner and notice updates that lines 5336 to 5341 do by hand today (4843 to 4848).
3. On a refusal that is still the latest choice, the entry point names the refusal with `setWindowNotice` only when `vp.cell === activeCell` (D6), and repaints the viewport from its committed state with `takeGrey` only when the caller passed `repaint`, skipped on a miss (S2). A superseded choice repaints nothing, because a newer choice owns the screen.
4. `resetView` keeps its geometric resets, its invert reset, its own `showIndex` and the declared draft clear, and calls `chooseWindow(vp, { index: 0 }, { propagate: true })` for the window part. Its `copyWindow(vp)` call at 4654 is removed, so the copy happens once, at the commit. `copyZoom(vp)` stays and now runs before the window commit (S1). For an undrawable current image, Reset clears the four fields directly under that guard and bumps the epoch before the routed call returns false.
5. `copyWindow` loops its targets and calls `chooseWindow(target, next, { propagate: false })` per target, where `next` is built per branch: the override from `win` with F-279's `from: "manual"`, the preset token gated by `presetOffered`, the colour-state copy as `{ index: 0 }`, and `fileWindowNumbers(image, source)` for the file state. The colour-kind, preset-offered, drawable, `remoteDisplayed` and new `signalDisplayed` guards stay before the call, and the active-cell guard reads the captured `wasActive`. F-274's unknown-function skip stays a skip: when the record names no pair, that target gets no `chooseWindow` call. No invert and no other non-window state travels (D7).
6. `applyRegion` is unchanged except that its final `chooseWindow` call keeps working under the new commit rules. Its pre-bump stays.
7. `scheduleLive` is unchanged (D2). The round-1 stale-draft equality check is not written.
8. `ensureSeriesWindow`'s catch keeps `seriesWindowRefused.add` (3288). `askSeriesWindow` gains a bounded one-round retry for a rejected fetch or a non-busy 5xx inside its existing `for(;;)` loop, and its definite ends stay `return null`. The retry counter is a separate bounded counter from F-275's discard rounds in the same loop (round-2 nitpick 5). The pump needs no new arm: after a sticky refusal `seriesWindowWanted` is false and 3151 paints (D5, S4). `schedulePrefetch` needs no change: its guard at 3737 already skips prefetching while the series window is wanted.
9. `refreshFrameWindows` 4888 gains `!seriesWindowWanted(vp, currentImage(vp))`.
10. `showIndex`'s colour-kind branch (3059 to 3066) gains the `windowChoice` bump, and its undrawable branch (3092 to 3103) gains only the epoch bump. Reset has the undrawable-guarded clear (D9).
11. The remote fold (D1): the routing table's window entries call the entry point with the remote trial, the choice commits at dispatch and the epoch guards the pending batch at frame flush, and the commit block writes the four fields and paints nothing locally on a remote viewport. The exact block is re-read on F-202's landed base.
12. New and updated browser controls, one per setter, listed in the acceptance inventory, land with the routes they need and no fixed waits, the correction S46 pass 3 S2 asked for and pass 4 applied. window.mjs exports `item` (263) for auto.mjs's AC11 import.
13. The N3 probe and rule land last, after the AC15 control reproduces the count. The probe is the control's init script, so the page's script block carries no test-only code.

Rejected alternatives: a new `WindowOwner` class or a `vp.windowOwner` object, because it forwards to the same fields and adds a place to look. A per-setter guard function each, because that is today's shape and it is how three passes found the same defect. Gating all of Reset on the reply, rejected under OQ1's closed answer. Retrying the series window inside the job more than once, rejected because the 503 busy loop is already the retry policy and a second in-job retry doubles the wait a reader feels for a failure the process has already answered. Routing the pump or the series window through `chooseWindow`, rejected under S5's ruling. The round-1 stale-draft equality check, rejected under D2. Repainting every refusal hit, rejected under the round-2 smell ruling: the option key names the one path whose screen can disagree with its state. Leaving the remote setter outside the entry point, rejected under the round-2 D1 ruling.

## Dependencies, write ownership and resources

**Dependencies.** F-208 (viewport records and layouts), F-209 (linked viewports), F-213 (presets, file rows and the region window) and F-227 (the pooled series window) are all `done` in the S46 rows of docs/sprints/BACKLOG.md, read at lines 354 to 372 in this session. F-204's paint paths and F-205's hold are landed on sprint/s48 at 0f6e4558 and are respected, not modified. No dependency is open. Source-level dependencies: the entry point calls `fetchGrey`, `requestGrey`, `showIndex`, `copyWindow`, `syncWindowList`, `setWindowNotice` and `releasePaintHold`, all present in page.html today, so the story adds no cross-crate dependency and no new module.

**Landing order.** F-280 lands last: after F-245's integration, after F-274, then F-279, then F-275, and after F-202, F-248, F-263 and F-265 where they touch the same lines, per the lead ruling at the top of this plan. This replaces the round-1 recommendation that F-280 go first, which F-274's own order ruling also replaces (F-274 plan, `grep -n "the order is F-274, then F-279, then F-280"`). F-275's Dependencies already conditions its pins on a later F-280 (F-275 plan, `grep -n "If F-280 lands first"`). If the sprint runs any pair in parallel despite the order, they take worker branches and the three-way integration per the workflow's parallel work section, with page.html the contested file.

**Write ownership and resources.** One writer on page.html's script block at a time. The S48 stories that carry claims on this file's window paths are named in the amendments. The controls live in the existing files: window.mjs for the window setters, auto.mjs for the series window and the tile rules, preferences.mjs for the stored default, colour.mjs for the colour region arm, worker.mjs for the remote fold control, and window-link.mjs for the D9 replacement case. The viewer-browser gate runs what `grep -c "node examples/folder-viewer/tests/browser/" bin/ocelli.sh` counts, 15 today and 17 after F-202 and F-274 register theirs, sequentially in one chain (bin/ocelli.sh 244 to 258), so no parallel browser use is added. The gate needs the release viewer binary and the Playwright Chromium install, and `ensureViewerBinary("release", true)` at window.mjs 910 builds or reuses it. No GPU is needed. No corpus. No wasm. No ledger is written by this story.

Writes:

- `examples/folder-viewer/src/page.html`
- `examples/folder-viewer/tests/preview.rs`, the pin rewrites and the census (D4, D3)
- `examples/folder-viewer/tests/browser/window.mjs`, new controls and the `item` export (D7)
- `examples/folder-viewer/tests/browser/auto.mjs`, AC9's update, AC11, AC15
- `examples/folder-viewer/tests/browser/preferences.mjs`, AC7's new case
- `examples/folder-viewer/tests/browser/colour.mjs`, AC3's colour arm (S8, D5)
- `examples/folder-viewer/tests/browser/worker.mjs`, AC19's control (D1)
- `examples/folder-viewer/tests/browser/window-link.mjs`, the D9 replacement case (D9)
- `README.md`, one sentence, at completion
- `docs/lld/series-open.md` and `docs/lld/viewport.md`, at completion

`tests/preview.rs` is also written by F-202, F-249, F-263, F-274 and F-275 in S48 (F-274 plan, `grep -n "preview.rs's concurrent writers" .claude/plans/F-274-design.md`), so the Rust edits are serialized by the same order.

## Verification and evidence reuse

Focused checks, in the implement-feature order:

```bash
npm run lint
npm run typecheck
bin/ocelli.sh test ocelli-folder-viewer --test preview
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate prose
```

`npm run lint` and `npm run typecheck` cover the examples tree per implement-feature's table row for `packages/` or `examples/`. `bin/ocelli.sh test ocelli-folder-viewer --test preview` runs the Rust contract pins and the new census (D4, D3). `bin/ocelli.sh gate viewer-browser` is the final required profile for this story's behaviour, and it is also where the folded findings are proved. `bin/ocelli.sh gate prose` covers the plan and any tracked prose the story touches. No Rust source crate changes, so no `cargo check` on a crate is owed, and if the implementer touches no manifest, the bindgen and pins gates are not invoked.

Evidence reuse: AC1 to AC3, AC8 and AC14 reuse existing controls with their existing gold. The new controls reuse `writePair` (auto.mjs 266), `enhanced` and `item` (window.mjs 272, 263), `sample` (auto.mjs 448), `settle` (window.mjs 493), `settled` (window.mjs 560), `dragImage` (window.mjs 510) and the route-holding pattern from window.mjs and auto.mjs, and preferences.mjs's `PAINT_PROBE` pattern for any paint assertion. The D9 replacement case reuses F-274's own window-link.mjs cases.

**F-274's retired mutation and its replacement.** Under the fold, the copy runs inside the entry point after the commit, where the commit's own `showIndex` has already painted the just-committed record from the trial's cached grey, so the drawn window equals the record at copy time and F-274's "send the drawn function instead of the record's" mutation (F-274 plan, the mutation list under Verification, `grep -n "Send the drawn function instead of the record" .claude/plans/F-274-design.md`) can no longer go red on AC10 and AC16. The replacement is a linked held-across-slice case in window-link.mjs: use named synthetic heldResetDistinctWindows with LINEAR40/400 and SIGMOID100/300 slices, call `dropCache()`, hold Reset's trial in A, ArrowDown, then release, and B's copied request must carry A's new image's file pair and function, not the pre-Reset drawn window. The retained discriminator is a copy that fires at the gesture instead of the commit: such a copy reads the pre-Reset drawn window, the preset's pair and function, and goes red on this case's request assertion. AC5 carries no claim in this replacement any more (round-2 ruling D9), because it has no linked target. F-274's request-level assertions in its AC10 and AC16 stay as they are and remain the record-read evidence.

Evidence invalidation: any further edit to page.html's script block invalidates every row, because the controls read the page's behaviour, not its source. A new viewer binary changes the host identity, so the gate reruns. The completion metadata stage is `/verify` after `/microscope` returns clean.

Performance: no performance claim is made. Reset from an inverted view adds one `/preview` on a cache miss, as Compatibility declares. The one-count-per-draw rule for `paintTiles` is a removal of work, not a threshold, and AC15 asserts a count, not a time. No release-build measurement is owed.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The story changes no allocation site. `paintTiles` and the entry point allocate no buffers. The AC15 counting probe is `addInitScript` code in the control (N1), not a page or viewport structure
- unsafe: none
- Tier A (WebGPU): n/a. The story changes no rendering or compute path. The LUT chain and every shader are untouched. The viewer's draw path is 2D canvas in this page and is unchanged
- Tier B (WebGL2): n/a. Same reason
- Tier C (CPU): n/a. Same reason. The window arithmetic the story routes stays in the local process's `LutChain`, which tier C shares, so a tier C host gets the same behaviour with no new row

All three rows are answered. The answer is "not applicable" for a defined reason: no rendering or compute behaviour is added or changed, so there is nothing to degrade or report unavailable. This is the legitimate answer design.md's step 5 names, not an omitted row.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| browser | Every numbered row AC1 to AC20: one control per setter holding the late request, the refusal invariants, the folded findings, the count probe, the remote pin and the focus-change pin | `examples/folder-viewer/tests/browser/window.mjs`, `auto.mjs`, `preferences.mjs`, `colour.mjs`, `worker.mjs`, `window-link.mjs` |
| contract | AC18, the rewritten pins and the declared-setter census | `examples/folder-viewer/tests/preview.rs` |

`fixture` is mandatory for pixel or geometry arithmetic under HLD 27.2 R3. This story writes none. The gold values the controls assert are the existing hand-computed ones from PS3.3 C.11.2.1.2.1 recorded at window.mjs 11 to 17, reused as required. AC13's inverted pair is derived in the control's comment under N3 from the same unrounded y and PS3.3 C.11.6's INVERSE, and AC10 and AC16's drag pairs and greys are derived in their controls' comments from the page's own drag mapping and the same section. A new control that asserted greys no derivation supports would be the defect R2 names, and none does.

## Parity surface covered

None. The story adds no parity row. The VOI LUT functions row (B-parity-surface line 27) is served unchanged. The floor behaviour this story takes from cornerstone is the ownership shape transcribed above, which is a property of the shell, not a row of the surface. cornerstone3D 5.8.2 has no equivalent defect to compare against, because its setter is synchronous. This is the declared departure in kind, not in measure, and it needs no deviation row because the HLD specifies no viewer page at all.

## Deviations

None. No new D-NN row is drafted. The plan cites no undeclared deviation, so `scripts/deviation_check.py` stays clean.

## LLD impact

`/complete-feature` step 9 updates two files.

- `docs/lld/series-open.md`, the Example viewer section (line 51 onward): the series window's failure lifetime under D5, the definite-answer stickiness, the one in-job retry, and the guarded tile paint sites.
- `docs/lld/viewport.md`: a short record of the window-change ownership in the shell, next to the Presentation and LutChain paragraphs at 124 to 138, naming `chooseWindow` as the one commit path, the per-viewport epoch, the D1 commit rule, the declared setters and the routed remote window choice. If the completer judges the page's shell behaviour does not belong in viewport.md, series-open.md's Example viewer section takes it instead. One of the two, not neither.

No new LLD file. No LLD file is created for the page, because the page is an example, and its durable rules live in the sections above.

## User-facing documentation impact

- `README.md`: one sentence. The refusal sentence at README lines 438 to 440, "A window row or a region window that the local process refuses leaves the image and the window as they were and puts the reason in the sentence line.", gains that the same rule now holds for a W/L drag, Reset and a linked copy. F-274 rewrites the surrounding window-copy paragraph in the same sprint, so the completer re-reads the paragraph on the landing base before editing.
- `examples/folder-viewer/src/use.html` (the Use book): no change. Searched this session for the window and refusal wording: the book's viewer paragraph at 275 is the library-build sentence and describes no commit rule, and no sentence says a window applies immediately.
- `examples/folder-viewer/src/more.html` (the More page): no change. The S48 row at line 215 already lists F-280 among the sprint's stories, the Link menu sentence at 344 describes features and not commit ordering, and the automatic-window paragraph at 480 already states the refusal fallback the D5 rule keeps.

The completer still runs implement-feature section 7's search over all three documents for every name the story changes, which is the instruction that catches what this section cannot foresee.

## Open questions

None. Round 1's five were closed by the lead's rulings recorded in the first amendment section. Round 2's ten defects, nine smells and seven nitpicks are recorded in the second amendment section and landed in the places named there. Two limits on what this plan can verify are stated where they are used and are not questions for the operator: the PS3.3 citations are taken through the HLD and the tree's own fixtures, because no copy of the standard is readable here (the round-1 record), and the N3 double-paint interleaving is reproduced by the AC15 probe before any rule is chosen (OQ4, S7).

## Lead amendment on the remote cell's window, 2026-11-23

The S48 whole-sprint review found that a remote cell replays each frame's own
window on every frame step, so a window drag is not kept across a scrub,
while a local cell keeps the reader's choice. F-202's plan intends the remote
behaviour, so this story's one-owner rule applies to local cells, and a
remote cell's window belongs to F-202 until its remote route carries a
window the reader set. The exception is declared here rather than left
implicit.
