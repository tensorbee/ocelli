# S48 final whole-sprint review, showcase viewer aspect

**Reviewed**: `sprint/s48` HEAD `e358faa66b8b8f91e5a9ffd43eae4bf65061431a`, tree `bffd6b7b9ba0f7b05b7a358d71e65e98a441441d`, clean working tree. Scope `git diff main..HEAD` over `examples/folder-viewer` and the README viewer sections, with the close-out delta `git diff 57008d7d HEAD` read in full for the viewer files.
**Author / reviewer**: the code was written by GLM and the coordinator. This pass is by a Claude microscope subagent that wrote none of the diff and none of the earlier S48 review records. Read-only. No cargo, npm build, browser suite, wasm build or `bin/ocelli.sh` run, because `gate --sprint` was running in this tree.
**Result**: 3 defects, 1 smell, 0 nitpicks

## Scope and what was not re-derived

The earlier records closed these, and this pass did not reopen them: the stale tree review `S48-sprint-review-viewer.md` (D1 to D4, S1 to S7), the nine `F-2xx-final-tree-pass-1.md` records, `S48-final-round1-pass-2.md` to `S48-final-round4-pass-5.md`, and `S48-completion-metadata-pass-1.md` to `-3.md`. The close-out delta `57008d7d..HEAD` closes F-263 final-tree D1 and D2 (`page.html:9360` to `:9365`, `:9573` to `:9587`), F-280 final-tree D1 (`more.html:192`), F-250 final-tree S1 (`compare.rs:111`) and S2 (`compare.mjs:944` to `:975`), and round 1's MONOCHROME2 MPEG-2 sentences (README `:334`, `use.html:294`, `more.html:184`). Each of those was read against the code on HEAD and found to say what the code does.

This pass looked for what one story's review could not see: two stories acting on one viewport, the histogram panel, and More rows whose status changed at completion.

## Acceptance challenged

- **F-248 and F-265 on one cell.** The histogram contract (`histogramClear` comment at `page.html:12419`, plan row "The previous cell's graph is never shown as current", README `:741` "The graph follows the scrubber, the active cell, the series selection") checked against a local waveform taking the active cell. It is rejected. See D1.
- **F-248 and per-viewport window ownership (F-280, with F-274's link off).** Checked whether the band follows the active cell's window when two cells show the same frame at different windows. It does not. See D2.
- **F-279's region window and F-280's D10 on the linked copy.** Checked whether the region setter keeps the gesture-time capture that the drag setter has. It does not. See D3.
- **More status marks after completion.** Checked whether each row's state matches the legend at `more.html:138` now that the completion diff dropped the open-work clauses. Two rows fail. See S1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git rev-parse HEAD HEAD^{tree}` | HEAD | now | `e358faa6...`, `bffd6b7b...` |
| `git diff 57008d7d HEAD -- page.html more.html use.html README.md render-worker.js compare.rs` | HEAD | now | 21 page lines (spline D1 and D2), 4 More rows, 1 Use sentence, 2 README hunks, 1 doc comment each in render-worker and compare.rs |
| `python3 scripts/backlog_check.py` | HEAD | now | 0, `311 F-IDs, 206 done` |
| `python3 scripts/prose_check.py` | HEAD | now | 0, clean over 1977 files |
| `npx vitest run examples/folder-viewer/src/page-spline.test.ts` | HEAD | now | 0, 10 passed |
| Code trace for D1 to D3 | `page.html` at HEAD, lines cited below | now | Traced to exact lines. Not driven in a browser, because the browser suites were off limits during the gate run |

## Defects

### D1, a local waveform in the active cell leaves the previous image's histogram drawn as current

**Where**: `examples/folder-viewer/src/page.html:12393` to `:12401` (`histogramTarget`), `:12598` to `:12623` (`scheduleHistogram`), `:6029` to `:6097` (`showLocalWaveform`, which has no histogram step), `:5592` (`loadSeries`) and `:13194` (`setActive`).
**What**: there are two triggers:
- Single cell: show a monochrome CT so the HISTOGRAM panel draws, then click an ECG waveform series row.
- Two cells: cell 0 shows the CT with its graph, cell 1 shows a local waveform, and the reader clicks cell 1.

Both triggers run `scheduleHistogram`. `histogramTarget` returns the waveform's image, because only `vp.remoteDisplayed` is refused (`:12396`). The token differs from the committed one. Then the drawn gate `target.vp.drawnKey !== noteKey(target.image)` (`:12619`) returns, and nothing is cleared, because a waveform never writes `drawnKey` (`:6521` and `:7459` are the only writes, both on grey paths). `drawGrey` refuses a signal viewport (`:7326`), so `histogramRepaintBand` never runs either. The panel keeps the CT's bars, band and caption, including the CT's image position, beside an ECG, with an empty note line.
**Why it is wrong**: the panel's own rule is "The last valid graph is never presented as current" (`:12419`). The fault path keeps that rule explicitly at `faultShown` (`:8073` to `:8076`). The remote frame keeps it through `histogramRefuseRemote`. README `:741` to `:742` and `more.html:459` say the graph follows the active cell and the series selection. The local waveform route arrived in F-265 and the panel in F-248, and neither story's review composed the two. The earlier viewer review recorded only that "A local waveform commits no grey, so the drawn gate never opens", which is true and is the cause here.
**Evidence**: code trace above. `grep -n "histogram" page.html` lists no call between `:5500` and `:6300`, the signal code.
**Scope and regression**: present on HEAD, in the folder viewer only. The smallest fix has three parts:
- Code: `scheduleHistogram` and `askHistogram` treat a target whose viewport is `signalDisplayed` or `signalRequest`, or whose image is `info.waveform`, like the remote case. They bump the generation, clear the panel and write one named sentence to `#histogram-note`.
- Docs: add that refusal to README `:745` to `:748` and to `more.html:470`.
- Regression: a `histogram.mjs` case with one CT series and one ECG series. Draw the CT graph, click the ECG row, then assert that `data-histogram-counts` is absent, that the caption is empty and that the note names the waveform. Repeat through `setActive` onto a waveform cell in a 2 by 1 layout.

### D2, switching the active cell between two cells that show the same frame keeps the old cell's window band

**Where**: `page.html:13176` to `:13202` (`setActive`), `:12614` (`scheduleHistogram`'s dedup), and `:12409` to `:12416` (`histogramToken`, which has no viewport term).
**What**: in a 2 by 1 layout, drop the same CT series into both cells on the same slice, with the window link off. Choose Lung in cell 0 and Soft tissue in cell 1, then click cell 1. The token is file id, frame, `image` and generation, so it equals `histogram.committed` and `scheduleHistogram` returns at `:12614`. Neither `setActive` nor `syncControls` (`:13218`) nor `commitLabels` draws a grey, and the band is repainted only from `drawGrey` (`:7339`) and the tile commit (`:7460`). So the band stays at cell 0's Lung edges while cell 1 shows Soft tissue. The band changes only when some cell draws again.
**Why it is wrong**: README `:738` says "with the active window drawn over them as a band", and `more.html:459` says "the active window drawn as a band over the bars". F-248's plan row for the two-cell switch assumes "The token changes", which is false when both cells show the same file and frame. After F-280 each viewport owns its window, so this case shows a window band that the active image is not drawn at. The bars are correct, since they do not depend on the window.
**Evidence**: code trace. `histogram.mjs:1309` to `:1313` and `:1785` to `:1788` exercise the switch only with a different image in each cell, so the token always changes there.
**Scope and regression**: present on HEAD. The smallest fix is to call `histogramRepaintBand()` in `setActive` after `scheduleHistogram()`, or on `scheduleHistogram`'s committed-token early return. The regression is a `histogram.mjs` case with one series in two cells at different presets, then `setActive(1)`, asserting that `data-histogram-band` changes to cell 1's edges with no new `POST /histogram`.

### D3, a focus change during the `/region` round trip drops the region window's linked copy

**Where**: `page.html:8751` to `:8792` (`applyRegion`), `:8482` to `:8494` (`chooseWindow` captures `wasActive` at its own entry), `:13481` to `:13482` (`copyWindow` returns when `!wasActive`), and `:13167` to `:13174` (`activateUnder`).
**What**: the region gesture ends at pointer-up (`:9240`), but `applyRegion` awaits `loadLibrary()` and `fetchRegion()` before it calls `chooseWindow`. Only then is `wasActive = vp.cell === activeCell` taken. Turn the window link on, draw a region window in cell A, and press or wheel over cell B before `/region` answers. `activateUnder` runs because `drag` is already null. The `still()` in `applyRegion` has no active-cell term, so A commits the region window. But `wasActive` is now false, so `copyWindow` returns, and B and every other linked viewport keep their old window with no sentence.
**Why it is wrong**: F-280's ruling D10 (`.claude/plans/F-280-design.md:171`, `:331`) and the comment at `page.html:8491` to `:8493` say "a focus change between the gesture and the reply cannot drop the copy". F-280's own backlog row names the region window as one of the setters that go through the entry point. README `:408` to `:409` says Window copies the source's window "on a region window". The drag setter calls `chooseWindow` synchronously at pointer-up (`:9236`), so AC20 covers it. The region setter is the one setter that reaches `chooseWindow` only after awaits, and no control covers it. A 410 on `/region` re-posts the whole file (`:8734` to `:8738`), which widens the window for this race.
**Evidence**: code trace. `grep -n "applyRegion(" page.html` finds one caller, `:9240`. The `window-link.mjs` region cases (around `:838`) copy without any focus change.
**Scope and regression**: present on HEAD. The defect predates F-280, but F-280's claim now covers it. The smallest fix has two parts:
- Code: capture `const wasActive = vp.cell === activeCell` at the top of `applyRegion`, before its first await. Pass it through a `chooseWindow` option that the entry point uses in place of its own capture.
- Regression: a `window-link.mjs` case with the link on. Hold `/region`, call `setActive(B)`, release, then assert that B's next request carries A's region pair as a `manual` override.

## Smells

### S1, More marks F-274 and F-275 Partial with no missing part stated, after both completed

**Where**: `examples/folder-viewer/src/more.html:189` and `:190`.
**What**: `more.html:138` defines Partial as "a working part exists and the missing part is stated". The completion diff `57008d7d..HEAD` removed each row's only stated gap, "its browser rerun and re-derived mutation catalogue are still open" and "its auto.mjs rerun and preview pin are still open". It left the mark at Partial. Both stories are `done` in `BACKLOG.md:400` and `:401` and in `CURRENT_SPRINT.md:24` and `:25`. Neither row now names a missing part.
**Why it matters**: a reader of the status matrix sees two finished features marked incomplete, with nothing to say what is missing. The next row edit has no basis for deciding which mark is right. F-280's row at `:192` stays Partial, but it does name its limit, the remote cell's window, so it is not included here.
**Smallest fix**: mark both rows Implemented. If a gap is meant, name it in the row instead. No test is owed.

## Nitpicks

None.

## Verified clean

- **Close-out spline repairs.** `splineTypeToken` (`:9363` to `:9372`) returns a stored token before it reads the live Scale input. The ring-less refusal (`:9573` to `:9590`) now fires only on a click within the distance of the control polygon, so a later spline is reachable. `page-spline.test.ts` passes, 10 of 10.
- **Window link composition.** `copyWindow` (`:13481` to `:13521`) skips remote and waveform cells in both directions and copies a region override as `from: "manual"`, as README `:413` and `:524` say. A preset goes only where offered, and only between images of the same colour kind. `fileWindowNumbers` returns null rather than a guess for an unknown function, an empty slot or a missing series entry. Reset copies the source's file window or its series' automatic window through `resetView` (`:8297`) with `propagate: true`.
- **One window owner.** `chooseWindow`'s `still()` (`:8512`) is the load token, the choice epoch and no draft. `applyRegion` keeps its own image and index terms before the call, so a region measured on one image is not applied after a move. `setActive` clears the old cell's draft and redraws it.
- **Pooled window.** `ensureSeriesWindow` and `askSeriesWindow` (`:6614` to `:6771`) discard a reply that carries a file marked changed and re-ask without it. The rule sentence with the reopen clause is in README `:371` and `:786`, `use.html:920` and `more.html:487`.
- **Remote refusals.** The five remote sentences in `use.html:1026` exist verbatim at `page.html:3540`, `:5063`, `:8254`, `:11449` and `:2385`. A remote image frame writes `REMOTE_MASK_UNAPPLIED` (`:3910`) on its corner at `:7897` to `:7899`, whatever the corners toggle says, which matches `more.html:159`, README `:174` and the F-247 carry in `CURRENT_SPRINT.md:188` to `:192`.
- **MONOCHROME2 MPEG-2.** The row is labelled monochrome (`:1777`). The video channel check at `:7132` to `:7135` still refuses a one-channel reply with "The video preview grid did not match its source." README `:334`, `use.html:294`, `more.html:184` and the F-242 carry now all say it does not display.
- **More rows for carried stories.** F-202 (`:183`) and F-245 (`:177`) read Partial and name their open parts. F-247 (`:159`) reads Implemented and names the remote limit, per the legend's "with the limits named". Delivery columns still read S48, which is the backlog's sprint column at this tree, and moving them is `/sync-sprint S49`'s job.
- **Patient data.** The close-out delta adds no logging. The new `compare.rs:111` sentence states the no-log contract.

## Limitations and handoff

- D1 to D3 are traced, not driven. No browser suite ran in this pass. Each finding names the browser case that would reproduce it.
- This pass did not read the F-263 measurement documents (`mark-documents.mjs`), the waveform painters or `serve.rs` routes beyond the region and histogram callers. Their per-story final-tree passes are the record for those.
- F-277, F-246, F-270, F-273 and F-278 are outside the viewer aspect, and so is the cross-cutting review.
- Next owner: the implementer repairs D1 to D3 and S1, and a fresh independent pass reviews that diff. The sprint-scope review is not clean at this tree.
