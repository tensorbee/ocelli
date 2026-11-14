# F-275, Pooled series window after a file changes

**Status**: approved
**Epic ref**: E38.66
**Sprint**: S48
**Estimate**: 1w

## Operator decision, 2026-11-14

The operator chose keep: retain the already pooled series window for this open session after a file changes. The in-flight discard rule still rejects a result based on refused bytes. Re-pool and drop are rejected alternatives. ACs already targeting keep are now the selected contract.

## Normative source, transcribed

The story row, `docs/sprints/BACKLOG.md` line 399:

> F-275 | E38.66 | S48 | Pooled series window after a file changes: when F-224 refuses a changed file in a series whose window F-227 pooled, the folder viewer applies one designed rule to that window, and the window is never recomputed from the refused file | All | 1w | F-224, F-227, F-245 | pending

The filing note, `docs/sprints/allocation.json` F-275 `notes`, quoted in full:

> Filed from the S46 whole-sprint review pass 1 smell S2. Today the pooled window stays in force, and dropping it would recompute from a file F-224 now refuses, so the rule is a design decision rather than a repair. Estimate 1w is a provisional lead suggestion, not measured and not capacity-approved.

The smell that filed it, `.claude/reviews/S46-sprint-pass-1.md` line 29:

> **S2** A changed file's pooled series window stays in force. Dropping it would recompute from a file F-224 now refuses, so the correct behaviour is not settled. Follow-up.

The F-227 story row, `docs/sprints/BACKLOG.md` line 372, the pooling design:

> Automatic window per series when the file has none: one window from the 1st to 99th nearest-rank percentile of modality values pooled over up to 16 frames spread through the series, each frame through its own rescale, leaving out stored zero and the Pixel Padding Value range, computed once in ocelli-pixel, labelled Auto window in the folder viewer, and every window in the file still used as it is

The F-227 plan, `.claude/plans/F-227-design.md` item 18, the invalidation list, at line 169. Item 18's re-post rule inside it was later replaced by the pass 16 D1 ruling quoted after it, and the invalidation list itself stands:

> **What invalidates the cached series window.** A new folder or synthetic open clears every series window (`dropCache`). A series change selects that series' own entry, computed on first view. Reset does not invalidate it, Reset returns to it. F-216 eviction does not invalidate it, because the window is a function of the sampled files' bytes, which eviction does not change. Eviction during the computation is F-216's 410 rule: the page re-posts the gone file once and retries the request once. A process restart is the same 410 path. Nothing else invalidates it, and a W/L drag, preset, file index or region window replace the shown window without clearing the entry.

The F-227 plan's lead rulings after review pass 16, at lines 490 to 495. D1, at line 494:

> **D1, every gone file is named and re-posted.** `/series-window` names every gone id in its 410, not only the first. The page re-posts all of them and asks again, and keeps doing so only while each round re-posts at least one id no earlier round posted, so it terminates. A series window is lost when a file cannot be posted, or when the sampled files do not fit the cache within the stopping rule's rounds. This replaces item 18's re-post once, retry once. Tests: a process restart and a 4 MiB cache that evicts files posted at open both end with the series window drawn on every slice, red on today's page.

D2, at line 495:

> **D2, a changed file leaves the series window intact.** The page posts only the files the sample picks, and a file F-224 has marked changed is left out of the pool and counted as skipped, so one changed file never blocks the series window. A test marks a file outside the sample and a file inside it, red on today's page.

The F-224 story row, `docs/sprints/BACKLOG.md` line 369, the changed-file clause:

> the folder viewer keys page caches by the picked File, lets the same folder be chosen again, and refuses to show a file that changed on disk

The F-224 plan, `.claude/plans/F-224-design.md` decisions 10 and 11 at lines 104 and 105, the detection rule and its limits. From decision 10, the load-bearing sentences:

> Measured in Chromium 151 (E1, E2): a rewrite that moves the file's modification time makes every read of the old `File` fail, and a rewrite that restores the modification time is read silently with the new bytes while `file.size` still reports the old length. The page probes `file.slice(0, 1).arrayBuffer()` for every file of the active series [...] A rejected read marks the `File` as changed. A changed file is forgotten on the server through F-226's route, its page caches are dropped, and if it is on screen the viewport shows the sentence "This file changed or was removed on disk after the folder was opened. Open the folder again to see it." instead of the old image. The status line counts the changed files of the series. The page does not try to read new bytes from a changed `File`, because its snapshot refuses.

Decision 11:

> **Limits, stated in the user documents.** A rewrite that restores the modification time is not detected, and the page keeps showing the held bytes until the folder is opened again. A change is noticed at the next focus, visibility change or series selection, not instantly. Other browsers are not measured.

The page's own restatement of the read refusal, `examples/folder-viewer/src/page.html` lines 3429 to 3434:

> The browser refuses to read a picked file whose modification time moved after it was picked, and that refusal is the only change the page can see. A rewrite that keeps the modification time reads without error and is not found.

The F-245 story row, `docs/sprints/BACKLOG.md` line 428:

> One showcase viewer for local, DICOMweb and future user-facing workflows

The library side of the pooled window, `crates/ocelli-pixel/src/auto_window.rs` lines 3 to 11:

> DICOM says nothing about a window for a frame that has none, and `open_frame` invents nothing: `WindowInput::Absent` means the caller chooses. This module is the one implementation of that choice, from the operator's answers of 2026-11-05. The pool measures modality values, PS3.3 C.11.1, each frame through its own stage, leaves out stored zero and the frame's own padding range, PS3.3 C.7.5.1.1.2, and takes the 1st and 99th nearest-rank percentiles as a LINEAR_EXACT window, PS3.3 C.11.2.1.3.2. A caller pools a whole series with [`AutoWindowPool`] or one image with [`auto_window`], which is a pool of one.

The process side, `examples/folder-viewer/src/serve.rs` lines 2349 to 2352:

> The reply's centre and width are the window's `f32` written by `Display`, the shortest text that parses back to the same `f32`, which the page sends back unchanged in `X-Ocelli-Series-Window`. This process keeps no series state.

The two-pass skip the story leans on, `examples/folder-viewer/src/series_window.rs` lines 254 to 265 and 290 to 295:

> An image is its file id and frame, or `None` for one the page could not offer, which is skipped when sampled. Two passes, review pass 16 D1: `present` checks every sampled id first and keeps nothing, and when any is gone the answer names every gone one and nothing is decoded. `load` then takes the pool and one sampled id, folds that image in under a decode permit, and gives the pool back.

```rust
let Some(id) = id else {
    skipped = skipped.saturating_add(1);
    continue;
};
```

The discard posture this story extends to the pool, `examples/folder-viewer/src/page.html` lines 3687 to 3689, `requestGrey`'s late-reply guard:

```js
// A reply that was on its way when the file was found changed carries
// the old bytes, so no cache keeps it and no viewport paints it.
if (changedFiles.has(image.file)) throw changedError();
```

cornerstone3D 5.8.2, the floor. There is no per-series pooled window and no on-disk change detection anywhere in the pinned packages. The nearest behaviour is the per-image fallback when a file declares no window, `tools/oracle/node_modules/@cornerstonejs/dicom-image-loader/dist/esm/imageLoader/createImage.js` lines 325 to 331:

```js
if (image.windowCenter === undefined ||
    image.windowWidth === undefined) {
    const windowLevel = utilities.windowLevel.toWindowLevel(image.imageFrame.smallestPixelValue, image.imageFrame.largestPixelValue);
    image.windowWidth = windowLevel.windowWidth;
    image.windowCenter = windowLevel.windowCenter;
}
```

and `@cornerstonejs/core/dist/esm/utilities/windowLevel.js`:

```js
function toWindowLevel(low, high) {
    const windowWidth = Math.abs(high - low) + 1;
    const windowCenter = (low + high + 1) / 2;
    return { windowWidth, windowCenter };
}
```

The search that supports "no analog". `ls` of `@cornerstonejs/core/dist/esm/utilities/` shows no `autoWindow` and no series pooling among the window utilities (`windowLevel.js`, `getVOIRangeFromWindowLevel.js`, `viewportVoiIntensityMapping.js`), and a grep for `voiDefault|autoWindow|defaultVOI` over `core/dist/esm/` returns planar controller files, none of which pool a window over a series or react to a file changing on disk. So the floor for this story is silent, and F-224's refusal plus sentence is the operator-approved departure already measured by `changed.mjs`.

One correction to the round-1 text, made by the round-1 review. Round 1 wrote that a browser cannot be told a `File` changed and that cornerstone never re-reads one. The correction: an uncached load of a file-based image re-reads the `File`, so a changed file's new bytes can enter a cornerstone-based viewer through a later load, and what the loader lacks is any detection or refusal of the change. Verification status of that correction: the two quotes above were matched against the pinned packages in round 1, and in this session `tools/oracle/node_modules` is absent, because `.gitignore` lines 33 and 52 ignore it, so the loader's re-read path could not be re-opened here. The pin itself is tracked, `tools/oracle/package.json` lines 26 to 27 name `@cornerstonejs/core` and `@cornerstonejs/dicom-image-loader` at 5.8.2, and the round-1 plan's search result is carried as the reviewer's finding rather than re-executed.

## Lead amendment after design round 1

The independent review of the round-1 draft found 3 defects, 7 smells and 5 nitpicks and confirmed over 25 facts. The sprint lead ruled on the three defects. Each ruling is stated once here and carried into the sections below.

**D1, the in-flight race has a designed outcome, and the story's scope changes.** The round-1 draft held the `/series-window` request in a route interceptor and expected the held reply to set the window once. That is wrong: the held request reaches the process after the change is marked and its file forgotten, so the correct sequence is 410 naming the changed id, then 200 with skipped 1. The lead ruled on the round-1 open question 3: the series window takes `requestGrey`'s discard posture, page.html 3687 to 3689. A series-window reply that carries a refused file's old bytes, landing after the refusal, is discarded and the pool is asked again without the file. AC3 and AC4 below expect exactly that. The wrong implementation to reject is setting the stale reply. This changes the round-1 scope sentence of no behavioural change: the page gains one behavioural change, the discard in `askSeriesWindow`, stated in Scope.

**D2, the duplicate-mark criterion is observable.** The round-1 AC6 drove the probe twice, but `probeFiles` skips a file already in `changedFiles` at page.html 3456, so a second probe can never fail anything. The criterion is now `markChanged(file)` called twice through `page.evaluate`, with `POST /forget` requests counted through `page.on("request")`, asserting one forget and no new `/series-window` request. It is AC7 below.

**D3, the weighing is rewritten truthfully.** The round-1 reasons understated what keeping costs and misdescribed dropping. The corrected weighing is under the rule statement. Its first reason now states the real cost of keeping: every other image of the series is drawn at a window computed partly from bytes no longer on disk. The rule and the user documents now add that the window reflects the files as read during this open and may differ from a reopen. Open question 1 stays the operator's, posed with the corrected options and this plan's recommendation.

**Smells and nitpicks, all adopted.** S1 named the navigation and tile pixel coordinates in AC1. S2 corrected AC1's wrong-implementation cell, a drop re-pools and the request count catches it. S3 rewrote the rewrite, the changed file's pixels get different content as well as a moved time, and the reopen is asserted against the rewritten folder's computed pool. S4 and S5 restated the source pins on map tokens with an exact census. S6 stated both restart cases. S7 gave each variant its own open or pair folder. The nitpicks corrected the cornerstone sentence, the new-open wording, added one line each on F-205's hold and F-204's held grey, labelled the diff row a review observation, and moved the window-list-row question into the non-goals.

## What the specification does not cover

1. **The HLD has no folder-viewer window policy.** The folder viewer is an example application, and `docs/hld/` is normative for the core. No HLD section names the pooled series window, so every decision below is made by this plan, not transcribed from one.
2. **F-227's invalidation list does not name a changed file.** Item 18 above says "Nothing else invalidates it", but it was written against the F-216 eviction and restart routes. F-227's amendment D2 covers a file that changed before the pool was computed. Neither names a file that changes after the window is in force or while the pool request is on its way. Those two orders are exactly this story, and the lead's round-2 ruling settles the second.
3. **The discard posture is adopted, not transcribed.** No source in `docs/hld/` says what a pooled-window request owes a file refused mid-request. The round-2 ruling adopts `requestGrey`'s posture, quoted above, as the series-window analogue. That is a plan decision recorded in the amendment section, and an operator answer for a different posture rewrites AC3 and AC4, not the code shape.
4. **cornerstone3D 5.8.2 has no analog at all** for the pooled window, the change detection or the discard, so there is no floor behaviour to preserve or exceed beyond F-224's already-approved departure.

## Problem and reproducer

Source identity: this design worktree at `0f6e4558` on `work/s48-design`, the tree `sprint/s48` opened at.

The scenario. A folder holds a series of 20 monochrome files that store no window. The viewer shows the series, F-227's pooled window is computed once and drawn. Then one file of that series is rewritten on disk with its modification time moved, and the probe marks it changed. F-224 refuses the file from now on. What happens to the pooled window, and what happens to a pool request that was already on its way?

Current behaviour, verified by reading the tree, not by assumption. `markChanged` at `examples/folder-viewer/src/page.html` lines 3482 to 3509 adds the file to `changedFiles`, deletes its post id, forgets it on the process through `forgetIds` at 2048 to 2053, drops its greys and thumbnails through `dropFileGrey` at 3522 to 3532, re-shows viewports that display it and counts it in the status line. It does not touch `seriesWindows`, `seriesWindowRefused` or `seriesWindowJobs`. `grep -n "seriesWindows\.\|seriesWindowRefused\.\|seriesWindowJobs\." examples/folder-viewer/src/page.html` finds the only `set` at line 3285 inside `ensureSeriesWindow`'s job and the only `clear` calls at lines 3232 to 3234 inside `dropCache`, which `readFolder` alone calls at line 2567. `seriesWindowWanted` at lines 3269 to 3273 therefore returns false for the changed series, no second request is made, and every other image of the series keeps drawing at the pooled window. `ensureFile` at lines 2072 to 2073 refuses the changed file before any held id is used, and `requestGrey` at lines 3687 to 3689 throws away a grey reply that was on its way when the file was found changed, so the changed file's bytes never paint and never cache. `askSeriesWindow` at lines 3335 to 3367 has no such guard: a 200 it has already received is returned to the job and set at 3285 whatever the probe marked meanwhile.

So today the pooled window stays in force, which is what the S46 review observed, and a reply computed from pre-change bytes lands and sets even when the change was marked while it flew. Why this is a story: the behaviour is unnamed, unpinned and undocumented, and the in-flight order is one edit away from setting a window computed partly from bytes the page has since refused. The S46 smell says the correct behaviour is not settled, so a plan has to settle it before the code is trusted.

Reproducer, the shape the new browser cases drive:

```text
open a 20-file no-window pair folder, show series 2, wait for the pool
rewrite s2-05.dcm with new pixels and its modification time moved
run the probe over series 2 through page.evaluate
observe: replies to /series-window for the open, tile labels and greys
```

and, for the in-flight orders, hold the `/series-window` request or its response with `page.route` between the change and the landing.

Commands:

```bash
bin/ocelli.sh test ocelli-folder-viewer --test preview
node examples/folder-viewer/tests/browser/auto.mjs
bin/ocelli.sh gate viewer-browser
```

Today no test names the after-pooling order or either in-flight order. `changedProblems` in `tests/browser/auto.mjs` lines 436 to 445 pins the before-pooling order only, and `a_mixed_series_skips_windowed_images` at `tests/preview.rs` lines 9215 to 9260 pins the `-` skip at request time.

## Scope, API and compatibility

The final map commit in ensureSeriesWindow owns the last source-validity
check. askSeriesWindow returns the window and the actual nonempty-id File
objects submitted for its accepted round. Its existing early discard check
is retained, but cannot substitute for the final check. In the consuming
then callback, recheck every submitted File against changedFiles and the
existing cache generation immediately before seriesWindows.set, with no
await or deferred callback between that check and the synchronous set.

If a newly refused File invalidates the answer, discard it and re-ask within
the same shared job, filtering refused files exactly as askSeriesWindow
already does. Joined callers await the final job outcome. Each discard must
name a newly refused submitted File, with a local Set proving bounded
progress, at most the open's submitted-file count. No new progress ends as
the existing sticky refusal. Keep the two existing seriesWindowRefused.add
sites inside ensureSeriesWindow, not a third discard-site refusal.


In scope:

- `examples/folder-viewer/src/page.html`: one policy change implemented by the early askSeriesWindow discard guard and the final synchronous ensureSeriesWindow guard/retry, with submitted File identities in the internal accepted-answer object and a markChanged rule comment. No public route or wire field changes.
- `examples/folder-viewer/tests/browser/auto.mjs`: new observed cases with their problems functions, reusing the existing pair fixture, reply watcher and sampler, each variant in its own pair folder.
- `examples/folder-viewer/tests/preview.rs`: one new source-pin test in the established `block_from` style.
- `README.md`, `examples/folder-viewer/src/use.html`, `examples/folder-viewer/src/more.html`: one sentence each in the existing changed-file and automatic-window paragraphs, including the new clause that the window may differ from a reopen.

Non-goals:

- No change to `serve.rs`, `series_window.rs`, `preview.rs` or `held.rs`. The process keeps no series state, so nothing on the server can go stale, and no server edit can implement or break this rule.
- No change to `crates/`, `packages/` or `tools/oracle/`. The pool maths in `ocelli-pixel` is untouched and stays covered by F-227's fixtures.
- No new refusal, no new wire field, no UI change.
- **The window list row for a refused image stays enabled.** The Auto row of an image whose file is refused keeps its present enabled state, and choosing it re-draws into the changed-file sentence. This is F-280's surface, it owns the window setters, and a second writer there would collide. Round-1 open question 2 is closed into this non-goal rather than left open.
- The remote DICOMweb path of F-245 is untouched. It has no file-change concept, and `remoteFetchInstance` leaves the local state alone, page.html line 1671.
- F-280's one-owner window refactor is not pre-empted. The pins below are written on map tokens, not on line numbers, and the Dependencies section states that F-280 moves the pins with the calls if it relocates them.

The rule, stated once. **A pooled series window, once set for an open, stays in force for the rest of that open. A file found changed never recomputes it, never clears it and never contributes bytes to it again, in any order: a change after the window is set changes nothing, a change while a pool request is on its way discards a reply that carries the refused file's old bytes and asks again without the file, and a change before the series' first view leaves the file out of the pool. Only a new open recomputes it, from the bytes the new open picks. The window reflects the files as read during this open and may differ from a reopen.**

The options, weighed truthfully, in the order that decided it. This is the round-1 weighing rewritten under the round-2 D3 ruling.

1. **Keep the pooled window for the open.** Recommended. The entry set before the change stays. The real cost, stated plainly: every other image of the series is drawn at a window computed partly from bytes no longer on disk and no longer held, and that window can differ from what a reopen computes. What it buys: no mid-reading flip of drawn images, no re-decodes, and the window stays a function of one open's reads rather than of the change history. Keep is order-dependent by nature. A change before the series' first view excludes the file from the pool under F-227's amendment D2, counted as skipped. A change after the first view keeps the file's pre-change bytes in the window. A reopen gives a third window computed from the files as they are then.
2. **Re-pool without the changed file.** Drop the entry and ask again. The changed file sends `-`, the process skips it, and the window lands from the rest. This makes the after-view result equal the before-view result, because both are the pool minus the refused file, at the cost of a mid-reading flip of every drawn image to a new window and up to 16 fresh decodes in the middle of reading. It also moves again with every further change, so a long reading session re-pools per change and the window becomes a function of the change history rather than of the series.
3. **Drop the window for the open.** Drop the entry and add the series to `seriesWindowRefused`, because a plain `seriesWindows.delete` re-pools: `seriesWindowWanted` at page.html 3269 to 3273 returns true for an absent entry and `ensureSeriesWindow` asks again. Every image falls back to its own window, `Auto window, this image`, and the series loses the one-window property F-227 exists for. Order-dependent too: before the first view it is per-image from the start, after the first view it flips mid-reading.

The reasons keep is recommended, in the order that decided it:

1. The changed file is refused whole. It draws nothing. The cost that remains is the one stated in option 1, every other image drawn at a window computed partly from bytes no longer on disk, and that cost is bought down to a documented sentence rather than paid in decodes and flips.
2. Dropping or re-pooling flips every drawn image of the series because a file the reader cannot see changed, and it re-keys or leaks the other files' cached greys, whose `cacheKey` embeds the pooled window text through `seriesHeader` at page.html 3220 to 3225. It contradicts F-227's item 18 without a reason.
3. The S46 reviewer's own argument: dropping it would recompute from a file F-224 now refuses.
4. The page is conservative about disk state everywhere else. F-224's limit decision says a rewrite that keeps the modification time is not detected and the held bytes stay until the folder is opened again. Keeping the window is the same posture, and the new clause about a reopen states its price in the documents instead of hiding it.
5. `heldId` at page.html lines 3300 to 3311 returns an empty id for a changed file, so any pool request the page makes after a change sends `-` for that file and the process skips it, `series_window.rs` lines 292 to 295. The never-from-the-refused-file property holds in every route the page has, including the re-ask the discard performs and the re-pool a new open takes.

What the rule means per route:

- Changed after pooling, pool already set: the entry stays. No request. Other images draw at the pooled window. The changed tile or viewport reads the changed-file sentence. The window is a function of bytes that no longer match the disk for that file, which the documents now say.
- Changed before the series' first view, request still to come: the pool is computed without the file, counted as skipped. This is F-227's amendment D2, already pinned by `changedProblems`.
- Changed while a pool request is on its way, two landings, one rule. If the request reaches the process after the forget, the process answers 410 naming the changed id, the re-post refuses at `ensureFile`, the line becomes `-`, and the pool is asked again without the file and set from the skipped pool. If the reply was computed from the pre-change bytes and lands after the refusal, the page discards it under the lead's ruling and asks again without the file, and that pool is set. Both landings set one window that is a function of the sampled bytes minus the refused file.
- The same folder chosen again: a new open. The folder input's change handler calls `readFolder` at page.html 2558, which calls `beginOpen` at 2057 to 2062, forgetting the previous open's ids on the process, and `dropCache` at 2567, clearing the entries. The pick hands the page new `File` objects, so `changedFiles`, a `WeakSet` keyed by the old objects at page.html 1257, does not carry the change, and the files are posted again and the pool computed again from the new bytes. This is F-224's "Open the folder again to see it".
- A process restart mid-open, both cases. If the window is already set, the entry survives, because only `dropCache` clears it and a restart clears nothing on the page. The old process's ids are gone, so a grey request for an image not yet drawn is re-posted from the page's own `File` objects and drawn at the kept window, which the new process applies as sent because it keeps no series state. If the window is not yet set, the restart is the 410 route of F-227's D1: the request names ids the new process does not hold, the page re-posts the named files, the pool is asked again, and a changed file's re-post refuses, so its line is `-` and the recomputed window excludes it. A changed file's new bytes enter only through a re-pick of the folder, never through a restart.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `markChanged` (page.html 3482) | `changedFiles`, `filePosts`, `forgetIds`, `dropFileGrey`, `noteChanged` | The one change handler. Reads no series-window map and writes none | Sentence on the file's tile or viewport, status count, no new request |
| `pumpMain` (page.html 3122) | `seriesWindowWanted`, `ensureSeriesWindow`, `fetchGrey` | Waits for the pool only while the entry is absent and not refused | Tiles paint at the pooled window after the wait |
| `seriesWindowWanted` (page.html 3269) | `seriesWindows.has`, `seriesWindowRefused.has` | Reads the maps, never writes | False for a series whose entry exists, so no re-ask after a change |
| `ensureSeriesWindow` (page.html 3278) | `askSeriesWindow`, the one `seriesWindows.set` at 3285 | One shared job per series per open, generation-guarded | Entry set from a 200 the discard guard accepted, refusal marked on anything else |
| `askSeriesWindow` (page.html 3335) | `heldId`, `repost`, `POST /series-window`, the new discard guard | `heldId` returns an empty id for a changed file, so its line is `-` | A 200 that named a since-refused file is discarded and the pool asked again, the rest stored verbatim with no page arithmetic |
| `/series-window` route (serve.rs 2353) | `series_window` in `series_window.rs` | Stateless. A `-` line is skipped when sampled, `series_window.rs` 292 to 295 | 200 with centre, width, sampled and skipped, 410 naming gone ids, 400 on nothing sampled |
| `/preview` application (preview.rs 1652 to 1672) | `FrameRequest.series_window`, `AutoSource::Series` | Applied only to an image that stores no window of its own | Corner label `Auto window` for series, `Auto window, this image` for image |
| `windowRows` (page.html 4712) | `seriesWindows.get` at 4723 | The Auto row's numbers are the entry's text | Row keeps the pooled text after a change |
| Thumbnails (page.html 2761 area) | `PLAIN_VIEW`, per-image windows | Never sends the series header | Unaffected by the rule |
| F-245's remote panel (page.html 1584 to 1687) | `DicomwebProvider` | No file-change concept, never calls `readFolder` or `dropCache` | Unaffected by the rule |

Unchanged consumers affected by the rule's documentation: every viewport in a series whose file changed after pooling, which keeps drawing at the pooled window, and the status line, which keeps counting changed files exactly as F-224 built it.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Entry set, request would re-ask | A file of the series marked changed | Entry unchanged, no request, redraw shows the sentence on the changed tile | Nothing cleared, other tiles keep their greys |
| Request on its way, reply computed from pre-change bytes | The change marked, then the reply lands | Reply discarded, ids of changed files re-derived to `-`, pool asked again without the file, set once from the skipped pool | The stale reply sets nothing, no third request follows the re-ask |
| Request held or re-sent after the forget | The request reaches the process | 410 naming the changed id, re-post refuses, line `-`, 200 with skipped 1, set once | A changed file's re-post never succeeds inside the open |
| Entry absent, change already marked | The series is first shown | Pool computed without the file, skipped counted, one entry set | A sample of nothing refused leaves per-image windows |
| Entry set, folder chosen again | New open | `beginOpen` forgets the old ids, `dropCache` clears, new pool from the new bytes | Old changed-file state does not carry |
| Entry set, process restarts | Grey or pool requests | Entry stays, greys re-post from the page's `File` objects and draw at the kept window | A not-yet-set window takes the 410 route, changed files skipped |
| Entry refused this open | A file of the series marked changed | Refusal unchanged, per-image windows continue | No re-ask, the refusal set is per open |

Invariants that span consumers:

- At most one pool request per series per open outside the discard and 410 rounds, and both are bounded. A change after the set adds no request.
- The page sends back exactly the strings it received. No page arithmetic on centre or width, F-227's item 17.
- A changed file's new bytes reach no pool and no preview through this open. The browser refuses to read the moved `File`, the process forgot the held bytes at the change, and a reply that may carry them is discarded.
- An image that stores a window of its own never reports `series` or `image`, unchanged from F-227.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `seriesWindows` entry per series key | The job in `ensureSeriesWindow`, page.html 3285 | The open's `cacheGeneration` and the series key | `seriesWindows.set` after a 200 the discard guard accepted | A 400 or an abort sets nothing or marks refused. A 410 re-posts the named ids and asks again under F-227's pass 16 D1 loop, and a changed file's re-post refuses at `ensureFile`, so its line becomes `-` and the next round ends the loop |
| Cached greys keyed with the pooled window | `rememberGrey` under `cacheKey`, which embeds `seriesHeader` | The `File` serial prefix and the window text | The grey enters `cache` | `dropFileGrey` removes a changed file's greys only. Other files' entries stay hit-able because their keys are unchanged |
| `changedFiles` membership | `markChanged`, page.html 3483 | The picked `File` object, per open | `changedFiles.add` | A repeat `markChanged` returns at once, page.html 3483. No second forget, no second grey drop, no new request |
| The process's held bytes | `postFile` at open | `FileId`, never reused | The 200 post reply | A forget removes the id. A re-post of a changed file refuses at `ensureFile` |

The commit point of the rule is `markChanged` itself for the after-order and the discard branch for the in-flight order. Both are idempotent and ordered before any redraw, so a change observed twice leaves the same state. There is no external resource: the maps are page-local, the process keeps no series state, and the browser owns the `File` refusal. A test failure after the change but before the assertions loses nothing, because the after-order is an absence of action and the discard replaces a reply that set nothing.

Two neighbours the rule leans on and leaves alone, one line each as the round-1 review asked.

- **F-205's hold.** A viewport held for F-205's stored-default trial is freed by `markChanged`'s own `vp.loadToken += 1` at page.html 3505, because `paintHeld` compares `paintHold` with `loadToken` at 2943 to 2945, so the rule needs no extra step for a held viewport.
- **F-204's held grey.** The changed file's on-screen grey is replaced by `markChanged`'s re-show at 3506, whose single-view fault path hides the stage at 4491 to 4499, and `dropFileGrey` at 3491 drops the cache copies, so no F-204 one-to-one repaint can put the old bytes back as the image.

## Numbered acceptance inventory

AC12: wrap askSeriesWindow in the browser control so that, after its JSON
has been read and its early guard has run, a queued microtask calls the
existing markChanged for a submitted synthetic File before the consuming
then callback. Start with no pooled window, release the held successful
reply and assert no stale window is committed. Exactly one bounded re-ask
excludes that refused File, and the fresh pool commits. A second identical
markChanged adds no extra round. The old page is semantic RED because it
sets the stale answer. The repaired page is GREEN at the actual map commit.
Retain the previous network-held cases as separate race controls.


The pair fixture and its numbers. `writePair` at `tests/browser/auto.mjs` lines 266 to 280 writes two no-window PT series of 20 slices of 32 by 32, series 2 at stored scale 2, and `series_sample(20)` picks indices 0, 1, 2, 3, 5, 6, 7, 8, 10, 11, 12, 13, 15, 16, 17, 19, so index 4 is outside the sample and index 5 inside it. The pools below were computed in this session with the case's own formula, `storedAt`, `ptSlope`, `seriesSample` and the nearest ranks, over the 16 sampled slices at scale 2. Pool A, all 16 sampled, is centre 128.5 and width 233 over 7056 values. Pool B, the same minus index 5, is centre 128.5 and width 233 over 6615 values, because removing slice 5 moves neither nearest rank for this fixture. Pool C, with index 5 rewritten to stored scale 8, is centre 270 and width 516 over 7056 values. A and B being equal is why the discard rows discriminate on the request sequence and the skipped fields rather than on the window numbers, and C being different is what makes the reopen observable.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A 20-file no-window series is shown in the four-tile view and its pooled window is drawn. The file at index 5 of the pair fixture, inside the sample, is rewritten with different pixels, `pixelsOf(5, 8)` under the same SOP and instance, and its modification time moved, and marked changed by the probe. Expected: no second `/series-window` request for the open, the kept window equals the pre-change pool A, centre 128.5 and width 233 to 0.01, the three unchanged tiles keep their `WW 233  WL 128.5  Auto window` labels and their grey bytes, tile 3 of index 5 reads the changed-file sentence, and in the single view the active slice's corner keeps the same WW, WL and `Auto window` suffix | `observeChangedAfterKeep` in `tests/browser/auto.mjs`. Navigation named: `page.keyboard.press("s")`, click the `#series-list` button `#2`, `Shift+G` for the four tiles, then two `ArrowDown` presses so the view index is 2 and the tiles hold indices 2 to 5, putting index 5 in tile 3. Tile labels read with `$$eval(".cell.active .tile-label")` as the existing cases do at auto.mjs line 594, tile greys from the `[data-tile]` canvases at pixel (16, 16) of each 32 by 32 canvas, the disc centre where every stored value is non-zero, compared with `exactGrey` as `seriesProblems` does, the single-view corner through `sample` after `setLayout(1, 1)`, replies from `watchReplies` | `markChanged` dropping the series' entry. A drop re-pools on the re-show, because `seriesWindowWanted` returns true for an absent entry, and the reply count catches it as a second `/series-window` request for the open | implementation, `viewer-browser` |
| AC2 | A change before the series' first view. Two orders. With only index 4 changed, outside the sample, the pool is computed from all 16 sampled files, the reply has sampled 16 and skipped 0, and the labels read pool A. With index 4 and index 5 both changed, the reply has sampled 16 and skipped 1 and the labels read pool B, which equals pool A for this fixture, so the two cases' labels agree while their skipped fields do not | The new `observeChangedOutside` case for the outside-only order, and the existing `changedProblems` at auto.mjs lines 436 to 445 for the two-file order, which already asserts marked 2, one window and sampled 16 skipped 1 | A rule keyed on sample membership, for example one that refuses the whole series window whenever any file of the series is changed, sampled or not, which shows `Auto window, this image` in the outside-only case where one pool over all 16 sampled files is wanted, or one that asks again per change, which the reply count catches | implementation, `viewer-browser` |
| AC3 | The `/series-window` request is held by a `page.route` interceptor before series 2 is first shown, a modification time move alone marks index 5 changed through the probe, then the request is released. Expected: the request reaches the process after the forget, so the replies are 410 naming the changed id and then 200 with sampled 16 and skipped 1, the window is set once from that pool, the labels read it, the changed tile reads the sentence, and no third request is made | `observeChangedHeldRequest`, the `page.route` hold of `observeSeriesSwitchDuringWait` at auto.mjs line 572, installed before the click so the open's own series-1 request passes and series 2's is the one held, replies sliced from the click as `observeChanged` does at 407 and 411 | Treating the 410 as a refusal, which marks the series refused and labels every tile `Auto window, this image`, or never re-asking after the re-post refuses, either of which leaves the series without its pooled window | implementation, `viewer-browser` |
| AC4 | The reply is computed from pre-change bytes and lands after the refusal. The interceptor answers series 2's request with `route.fetch()` and holds the response while all ids are present, a modification time move alone marks index 5 changed and the probe forgets its id, then the held 200 with sampled 16 and skipped 0 is fulfilled. No pixels are rewritten in this case, because the process pools the bytes it held at open and the disk bytes enter nowhere, so the case isolates the landing order. Expected: the job discards that reply because it may carry the refused file's old bytes, re-derives the changed line to `-` through `heldId`, asks again, and the second 200 with skipped 1 sets the window. The recorded replies are exactly two 200s with skipped 0 then 1, and the labels match the second reply's numbers. Pool A and pool B are numerically equal for this fixture, so the sequence and skipped fields are the discriminators, not the window numbers | `observeChangedDiscard`, the `route.fetch` and `route.fulfill` hold pattern, with later requests passed through | Setting the stale reply, which makes one request with skipped 0 and no re-ask, so the recorded statuses are one 200 instead of two 200s with skipped 0 then 1 | implementation, `viewer-browser` |
| AC5 | After AC1's change, the same folder is chosen again. Expected: one new `/series-window` request for the new open, the pool equals pool C, centre 270 and width 516 to 0.01, which differs from the kept pool A and is the pool of the rewritten folder computed by the case's own formula, and the rewritten file draws again at that window, because the refusal is per open | The reopen phase of `observeChangedAfterKeep`, one case, two opens, one pair folder | Keeping the old entry across opens, which sends no new request and keeps pool A, or carrying the changed-file state into the new open | implementation, `viewer-browser` |
| AC6 | After the change, the active cell's window list row `Auto window` keeps the pooled centre and width text. Its `.window-numbers` span still reads `WW 233  WL 128.5`, not `this image`, which is what a null entry renders | The same browser case reads `#window-list`'s auto row | `windowRows` reading a cleared entry at page.html 4723 | implementation, `viewer-browser` |
| AC7 | `markChanged` is called twice on the same file through `page.evaluate`. Expected: the second call returns at once, exactly one `POST /forget` is counted and no new `/series-window` request | `observeChangedTwice`, with a `/forget` counter shaped like the `counter` helper at auto.mjs lines 473 to 479, the file from `seriesByKey` as `observeChanged` finds it at 403 | A repeat mark that forgets again or re-pools. The round-1 criterion of running the probe twice could never fail, because `probeFiles` skips an already marked file at page.html 3456 | implementation, `viewer-browser` |
| AC8 | The page source: `markChanged`'s body names none of the map tokens `seriesWindows`, `seriesWindowRefused` or `seriesWindowJobs` | `the_changed_file_leaves_the_pooled_series_window_intact` in `tests/preview.rs`, `block_from(page, "function markChanged(")` | Any of the three maps mutated in the change handler, which is the drop the rule refuses | implementation |
| AC9 | The page source, an exact token census: `seriesWindows.set` appears exactly once, inside `ensureSeriesWindow`'s job at page.html 3285. `seriesWindows.delete` and `seriesWindowRefused.delete` appear zero times in the whole page. `seriesWindows.clear()`, `seriesWindowJobs.clear()` and `seriesWindowRefused.clear()` appear exactly once each, inside `dropCache` at 3232 to 3234. `seriesWindowJobs.set` and `delete` are the job's own bookkeeping and are outside the pin | The same test, counting occurrences in the page text returned by `one_exchange` | A second setter or a clearer outside `dropCache`, which is how a drop or a re-pool would be smuggled in | implementation |
| AC10 | The diff touches no file under `examples/folder-viewer/src/serve.rs`, `series_window.rs`, `preview.rs` or `held.rs`, and none under `crates/` | Review observation at review time, on the diff itself, and the gate list in sprint verification | A server-side series window cache that survives the forget, reintroducing stale server state | review observation |
| AC11 | `README.md`, `examples/folder-viewer/src/use.html` and `examples/folder-viewer/src/more.html` each state the rule and the clause that the window reflects the files as read during this open and may differ from a reopen | Prose review of the three files, and `bin/ocelli.sh gate prose` | Documentation that names a recompute, or silence where the changed-file and auto-window paragraphs already speak | implementation |

## Approach

The smallest implementation in terms of the transcribed source is the discard guard, the pin, and the documents.

1. `examples/folder-viewer/src/page.html`, `askSeriesWindow`, lines 3335 to 3367. In the reply handling of the existing `for (;;)` loop, after a 200 whose JSON parses and before it is returned to the job, check the lines the request carried. If any line with a non-empty id names a file now in `changedFiles`, the reply may carry that file's pre-change bytes, so it is refused the way `requestGrey` refuses a late grey reply at 3687 to 3689. The discard re-derives those lines' ids through `heldId`, which returns "" for a changed file at 3301, and continues the loop. The next request names the refused file `-`, the process skips it when sampled at `series_window.rs` 292 to 295, and the pool that lands is a function of the sampled bytes minus the refused file. The rounds are bounded, because each discard round moves every changed file's line to `-` and a file is marked changed at most once per open. A comment cites F-275 and the round-2 ruling. `markChanged` gains a comment naming the rule, two or three lines, in the comment style the surrounding F-224 and F-227 blocks use. ensureSeriesWindow also gains the final synchronous guard and bounded same-job retry described in Scope. askSeriesWindow returns its accepted round's submitted File identities with the window. markChanged still never clears an already committed window, which keeps the keep-policy pins true.
2. `examples/folder-viewer/tests/browser/auto.mjs`: new observed pairs, built from the existing pieces, each variant with its own pair folder written by `mkdtempSync` as `pairRestart` and `pairChanged` are at lines 850 and 851. The pair fixture comes from `writePair` at 266 to 280, and the rewrite is a helper that writes `slice` output with `pixelsOf(5, 8)` under the same SOP, series and instance and stamps the time with `utimesSync` as `observeChanged` does at 400. `watchReplies` at 321 to 328 records reply bodies and statuses, `sample` at 448 to 459 reads the single view's corner line, fault and grey, `$$eval(".cell.active .tile-label")` and the `[data-tile]` canvases read the tiles, the way the existing cases read labels at line 594, `setLayout` runs through `page.evaluate` as the linked case does at 742 to 745, and a new `/forget` counter is shaped like `counter` at 473 to 479. The expected pools come from the module's own `seriesSample`, `storedAt`, `ptSlope` and nearest-rank arithmetic applied per slice scale, in the style of `expectedWindow` at 154 to 171. The runner `main` registers the new cases beside `changed` at lines 859 to 911, declares their results, calls their problems functions in the `concat` at 900 to 911 and prints one line each. No `bin/ocelli.sh` edit is needed, because `auto.mjs` is already in the `viewer-browser` arm at bin/ocelli.sh line 252 and in the `--list` description at line 70.
3. `examples/folder-viewer/tests/preview.rs`: one new `#[test]` in the style of `the_page_keys_pixels_by_file_and_probes_for_changes` at lines 5428 to 5505, which reads the page text through `one_exchange(b"GET / HTTP/1.1...")` and asserts with `block_from` and `find`. The new test asserts AC8 and AC9: the `markChanged` block contains none of the three map tokens, and the census of `seriesWindows.set`, the two deletes and the three clears is as AC9 lists.
4. The three documents, one sentence each, in the paragraphs named under documentation impact.

Existing providers reused: `probeFiles`, `seriesFiles`, `changedFiles`, `watchReplies`, `sample`, `counter`, `writePair`, `slice`, `pixelsOf`, `exactGrey`, `block_from`, `one_exchange`. Nothing new is exported by the page, because the transport guard and final commit guard stay internal to askSeriesWindow and ensureSeriesWindow.

Rejected alternatives:

- Dropping the entry on change. Flips every drawn image of the series to its own window, forces the other files' cached greys to be re-keyed or leaks them, because their `cacheKey` embeds the pooled window text through `seriesHeader` at page.html 3220 to 3225, and contradicts F-227's item 18 without a reason. A plain `delete` without the refused-set addition re-pools, which is worse still.
- Re-pooling without the changed file on every change. Makes the after-view result equal the before-view one, priced at a mid-reading flip and up to 16 decodes per change, and the window moves with every further change.
- Server-side series state so the process could recompute. The process keeps none by design, serve.rs line 2352, and reintroducing it would create exactly the staleness F-224 removed.
- Accepting either in-flight landing without the guard, the round-1 position. The 410 landing already excludes the file, but the pre-change landing sets a window computed partly from refused bytes, which is exactly the story's prohibition. The guard costs one comparison and one bounded re-ask.

## Dependencies, write ownership and resources

Declared dependencies: F-224 done, F-227 done, F-245 in progress. F-245's dependency is satisfied by its integrated state at `ac962c64`, `F-245, integrate the one showcase viewer for local and DICOMweb sources`, because the folder viewer is the one showcase viewer since then and the rule is a folder-viewer page rule. F-275 needs nothing from F-202.

Source-level dependencies: the browser cases need the pair fixture, the reply watcher, the sampler and the counter in `auto.mjs`, and the release viewer binary through `ensureViewerBinary("release", true)` at auto.mjs line 840 with Chromium installed for `tools/bench`. The source pin needs `block_from` and `one_exchange` in `tests/preview.rs`.

Files that cannot have concurrent writers:

- `examples/folder-viewer/src/page.html`, written in S48 by F-245's fix rounds, F-202, F-274, F-279 and F-280. F-275's page edit is the guard and a comment, but the file is shared, so F-275's page edit waits for F-245 to close and does not run beside F-280, which rewrites the window setters the rule protects.
- `examples/folder-viewer/tests/preview.rs`, written by F-277 and F-279 in S48.
- `examples/folder-viewer/tests/browser/auto.mjs`, written by no other S48 story's plan, though F-280's per-setter browser controls could land beside it if its series-window control is written there, so the two cases must not be written at once.
- `README.md`, `use.html`, `more.html`, shared with F-279's documentation edits. F-278's comparison page is `tools/bench` and `docs/benchmarks/`, not these files, per its backlog row at `docs/sprints/BACKLOG.md` line 401.

Safe order: F-275 after F-245 closes, before F-280 starts, in any order relative to F-274, F-277, F-278 and F-279 as long as page.html and tests/preview.rs are not written at the same moment. If F-280 lands first, its one-owner entry point must keep the rule, and it must move AC8 and AC9's pins with the calls: the pins are on map tokens, so a refactor that relocates the `set`, the deletes or the clears updates the pin's expected locations in the same change, and the counts themselves stay.

Exclusive resources: none. No GPU, no corpus, no oracle. The browser cases start and stop their own viewer per case and leave no long-lived server.

## Verification and evidence reuse

Focused checks, read from the command exit codes and never from a pipe:

```bash
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh test  ocelli-folder-viewer --test preview
bin/ocelli.sh clippy ocelli-folder-viewer
npm run lint
node examples/folder-viewer/tests/browser/auto.mjs
bin/ocelli.sh gate prose
```

`npm run lint` is in the table for `examples/` diffs. The browser cases are also covered by `bin/ocelli.sh gate viewer-browser`, which runs `auto.mjs` in sequence. The final profile is the sprint verification at close, per the workflow's once-per-sprint rule.

Input and tool identities: the pair fixtures written by `auto.mjs` into fresh temp folders per case, the release viewer binary via `ensureViewerBinary("release", true)`, Chromium through `tools/bench`'s pinned Playwright.

Evidence reuse: F-224's `changed.mjs` cases and F-227's `changedProblems` stay green and are not re-run by this story beyond the gate. The `-` skip stays pinned by `a_mixed_series_skips_windowed_images` at tests/preview.rs 9215 to 9260. The `auto.mjs` cases that mark no file double as the guard's no-change control, because each asserts its exact reply counts and the guard must not fire without a marked file, and `changedProblems` is the other control, its changed files sent as `-` lines from the start, so the guard has no non-empty changed id to refuse there either.

Semantic RED, stated precisely. The old source keeps the window after a change, so the after-order rows have no red-on-old-source. The in-flight rows do. On the old source, AC4's case records one 200 with skipped 0 and no second request, because the job sets the stale reply, which is the wrong implementation, so AC4 is red on the old page and green on the repaired one, and that RED and GREEN pair is retained in the acceptance record. AC3's old-source red depends on the 410 route landing, which the old page already does, so AC3 is green on both and pins the sequence rather than the repair. The wrong-implementation controls after the repair: the implementer adds one line to `markChanged`, `seriesWindows.delete(seriesKey of the file's series)`, runs the cases, records AC1 and AC7 failing on the reply count, then removes the line and records green. The second control is to delete the guard's discard branch, which makes AC4 fail on its recorded statuses. A missing API compilation failure proves nothing here, because the pins are text assertions.

What invalidates the evidence: any later edit to `markChanged`, to `askSeriesWindow` or `ensureSeriesWindow`, to `dropCache` or to the `cacheKey` series-header embedding, and F-280's refactor of the window setters. Each such edit re-runs the browser cases and the source pin before it is trusted.

No performance claim is made. The guard adds one comparison to a reply path that already awaited a network round, and the pool cost remains F-227's AC17, whose thresholds are unchanged.

## Boundary and tier

- wasm-bindgen: not touched. The diff has no `crates/` or `packages/` file.
- Pixels across the boundary: no. The rule is about which window text the page sends and keeps.
- Render-loop allocation: none. No render path is touched.
- unsafe: none.
- Tier A (WebGPU): n/a. No rendering or compute feature is added or changed. The window is applied by the existing `/preview` path, and the diff touches no shader, pipeline or tier decision.
- Tier B (WebGL2): n/a, for the same reason.
- Tier C (CPU): n/a, for the same reason. The folder viewer's preview path is the existing CPU path in the native process and is unchanged by this story. A kept window is data, not a compute path, so there is no unavailable case to report.

All three rows are answered rather than omitted. The story's feature is a policy on an existing text parameter, and the tier question has no row it could land in.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| browser | The rule end to end in Chromium: the keep order in both view modes with tile coordinates, the before-first-view orders, the held-request sequence, the discard, the reopen against the rewritten folder's pool, the window list row and the duplicate mark | `examples/folder-viewer/tests/browser/auto.mjs`, new cases, run by `viewer-browser` |
| source pin | The page source keeps the rule against a one-line regression and the exact map-token census | `examples/folder-viewer/tests/preview.rs`, new test |
| regression | The change-before-pooling order and the `-` skip stay green, and the reply counts of the `auto.mjs` cases that mark no file stay exact | Existing `changedProblems` in `auto.mjs` and `a_mixed_series_skips_windowed_images` in `tests/preview.rs` 9215 |

No new `fixture` row and no new hand-computed values, deliberately. The story adds no pixel or geometry arithmetic. The pool's own arithmetic stays covered by F-227's AC1 to AC9 fixtures in `crates/ocelli-pixel/tests/auto_window.rs`, whose values are hand-computed against PS3.3 C.11.1, C.7.5.1.1.2 and C.11.2.1.3.2. HLD 27.2 R3 is satisfied by not touching the arithmetic at all. The pools quoted in the acceptance rows are computed by the browser case's own formula at run time, in the style of `expectedWindow`, not hand-typed constants.

## Parity surface covered

None. `docs/hld/B-parity-surface.md` line 27 lists the VOI LUT functions row, LINEAR, LINEAR_EXACT and SAMPLED_SIGMOID, which this story does not touch. The pooled window is a declared viewer policy and not a parity row, as `more.html` line 480 already says. No observation on the surface is established or lost.

## Deviations

None. The rule keeps the behaviour the S46 review observed for the after-order, adds the discard for the in-flight order, and no HLD text covers the folder viewer's window policy, so there is nothing to depart from. If review prefers a different rule, that is still no deviation, because the HLD is silent here.

## LLD impact

`docs/lld/cache.md`, the section "The folder viewer, an external consumer" at line 162: one sentence naming the rule and the discard, beside the forget paragraph at line 279, including the clause that the window reflects the files as read during this open and may differ from a reopen. No other LLD file. `docs/lld/pixel-pipeline.md` is untouched because `ocelli-pixel` is untouched, and `docs/lld/benchmarks.md` is untouched because no workload or bound changes.

## User-facing documentation impact

- `README.md`, the changed-file paragraph at line 333: the rule sentence after the sentence about the other tiles still drawing in Four images, including the reopen clause.
- `README.md`, the automatic-window paragraph at lines 634 to 642: the rule sentence after the refused-series sentence.
- `examples/folder-viewer/src/use.html`, section 12's changed-file paragraph at line 897: the rule sentence.
- `examples/folder-viewer/src/more.html`, the Automatic window section's page paragraph at line 480: the rule sentence.

Each sentence says the same thing in plain words: the window the series was drawn at stays, a changed file never recomputes it and never contributes to it, a reply that would carry its old bytes is thrown away and the window is asked again without it, the window reflects the files as read during this open and may differ from a reopen, and opening the folder again computes it again from the files as they are then.

## Open questions

None. The operator selected keep in the2026-11-14 consolidated round.
Retain the already pooled window for the open and discard in-flight answers
that used refused bytes. AC1 through AC9 and AC11 target that selected rule.
Actual tests and documentation remain implementation evidence, not supplied
by this decision.

## Lead amendment after design round 2, 2026-11-14

This section is authoritative over every earlier sentence it touches.

**AC1 leaves tile mode with a second Shift+G** (or `setTileMode(activeViewport(), false)` through `page.evaluate`), then settles and samples. `setLayout(1, 1)` does not leave tile mode and is not used.

**AC3 and AC4 pin the release order.** Click and wait until series 2's request is held (its response, for AC4). Then move index 5's time with `utimesSync`, run the probe, and `page.waitForFunction` until `changedFiles` holds index 5's file. For AC3 also `page.waitForResponse` on POST `/forget`. Only then `route.continue()` (AC3) or `route.fulfill()` (AC4).

**AC7's precondition** is AC1's navigation with index 5 in tile 3, series 2's pool set and the file posted, so a delete in `markChanged` would ask for a new window and a `/forget` exists to count.

**The weighing.** Reason 3 for keep is withdrawn: re-pooling sends `-` through `heldId` and never reads the refused file, as reason 5 shows. The operator is told plainly that choosing re-pool or drop adds a map change to `markChanged` and flips the AC8 and AC9 pins, and that a posture other than discard removes the guard.

**Smaller fixes.** The guard discards any reply whose request named a changed file with a non-empty id, sampled or not, because the page cannot tell sampled lines from unsampled ones, so an unsampled change costs one extra round. AC9's census also pins `seriesWindowRefused.add` exactly twice, both inside `ensureSeriesWindow`. The cornerstone 5.8.2 quote is cited from the main checkout's `tools/oracle/node_modules`, which was read. The rewrite helper's `slice()` names every field it keeps: modality PT, number 2 and `slope: ptSlope(5)`.
