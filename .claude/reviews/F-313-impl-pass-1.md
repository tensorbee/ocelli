# F-313 review, impl pass 1

**Reviewed**: staged tree `8b1472ef02c2e507f8940ef280239bb8956cfbf4` from `git write-tree` in `/data/projects/ocelli-f313`, HEAD `4b762db2` plus the staged change set. No unstaged tracked changes. Mutations were applied to `examples/folder-viewer/src/page.html` in that worktree as the lead allowed, each followed by a release rebuild, and the file was restored and confirmed byte-identical to the index with `cmp`. The release viewer was rebuilt from the staged page at the end and `target/*/incremental` was cleared.
**Author / reviewer**: the author is the F-313 implementer. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents.
**Result**: 1 defect, 1 smell, 2 nitpicks

## What was checked

- **Retry loop.** `staleRetried` allows one retry per pump run. The retry `continue`s to the top of the loop, which reads `viewIndex`, `currentImage`, `cellShown` and the key again. So it asks for the slice shown at that moment, never the slice that was refused. A second refusal reaches the named notice. No loop was found.
- **Double draw.** `runSegEdit` calls `redrawSegSession` before its `finally` resolves `settled`. A pump parked on `job.settled` is still `mainBusy`, so the redraw's `showIndex` aborts an idle controller and gets `mainTail` back. The parked pump then wakes under the new key and sends one request. A pump that is mid-request gets an `AbortError` with `moved()` true and continues. No path paints twice for one state.
- **Deadlock.** `settled.resolve()` is in `runSegEdit`'s `finally`, so a refused, invalid or retired edit still resolves it. `retireSegFile`, `readFolder` and the pagehide path null `segEditJob` but not the job the pump captured, and that job still settles when its fetch returns. Nothing `runSegEdit` awaits depends on a viewport pump. See N2 for the one wait that has no bound of its own.
- **Common path.** When the edit's frame is still shown, `redrawSegSession` already ran before the change. The unconditional call adds work only when the frame is not shown (slice changed, active cell changed), and that is the case being fixed. A retired session returns before the call, because `segSessionCurrent` fails.
- **Other series and history steps.** The retry requires `job.session === segEditSessions.get(image.seriesKey)`, so another series' edit never parks this pump. Undo and redo run through `runSegEdit` with a job and `settled`, so they get the same wait. `discard-redo` calls `requestSegEdit` directly, adopts no revision and is not a job.
- **AC2 ordering.** `holdEditReply(true)` reports `held` before `route.fetch()`, so the native session cannot commit while it waits. The test waits for slice 1 to be painted before the release. The ordering is forced.
- **AC1 ordering.** Not forced, see D1.
- **Prose.** `prose_check.py` is clean. The `use.html` sentence matches the behaviour. The LLD paragraph overstates what is redrawn, see S1.

## Defects

### D1, AC1 does not force the ordering it names and passes with both fixes removed

- **Path**: `examples/folder-viewer/tests/browser/segmentation.mjs:1938-1949`.
- **Trigger**: the AC1 block releases the held `/seg-edit` reply as soon as `page.waitForResponse` sees the `409 seg-stale` preview. That event fires on the response headers. The page still has to read the body in `requestGrey` (`await response.text()`) and then reach `pumpMain`'s catch. The release, `route.fulfill`, the page's `response.json()` and the revision adoption all race that read. When adoption wins, the catch sees `moved()` true and continues, which is the pre-F-313 path. The refusal-before-landing ordering, which is the bug's first outcome, is then never exercised.
- **Expected**: per the plan's AC1 row, removing the retry turns it red, and removing both fixes turns it red.
- **Actual, measured**:
  - Retry removed (`if (false && ...)`): red in 4 of 6 runs at line 1949, green in 2.
  - Both fixes removed, the original bug: the AC1 block passed, 1 of 1. The run went red only later at AC2's `currentPaint` (line 1994).
  - With a probe in the catch, the fixed page took the retry path (`moved=false job=true`) in 1 run. The mutant runs above show the other ordering also occurs.
- **Contract violated**: microscope section 2, a test that passes on the wrong code. Also the plan's AC1 mutation column and "the test holds the `/seg-edit` reply ... and presses the arrow key inside that window", which does not hold the reply long enough to pin the order.
- **Smallest regression**: hold the reply until the page has handled the refusal, not only until the header is seen. For example, await `(await stalePreview).finished()` and then one page-side macrotask round trip before `heldLabel.release()`. Then confirm that removing the retry goes red in every one of several runs, and that removing both fixes goes red at AC1.

## Smells

### S1, "every shown viewport of the series" is redrawn, but viewports with an editor reason are skipped while their key still names the revision

- **Path**: `examples/folder-viewer/src/page.html:7372-7376` (the comment), `page.html:7309-7315` (`redrawSegSession`), `docs/lld/feature-availability.md:214-215`.
- **Trigger**: a second cell shows the same series under Linear interpolation, 1:1 display or an applied presentation state. `segEditRevision` (`page.html:7132`) excludes only tile mode, MPR and remote cells. So that cell's `cacheKey` ends in the edit revision and its preview carries `X-Ocelli-Seg-Edit`. `redrawSegSession` skips every viewport for which `segEditorReason(vp)` is non-empty, and that function returns a reason for Linear, 1:1 and presentation state.
- **Expected**: the comment says "Every shown viewport of the series names the new revision in its key from here, so each one is redrawn". The LLD says the page "redraws every shown viewport of the series".
- **Actual**: such a cell keeps the old revision's picture under a key it no longer names, with no notice, until something else redraws it. This is found by reading the code, not by execution. `clear-presentation` at `page.html:5928` already repairs the presentation-state variant on clear, which shows the gap is known for that one case.
- **Contract violated**: the plan's stated rule "No stale picture stays on screen without either a repaint or a named fault", and a prose claim stronger than the code.
- **Smallest regression**: filter `redrawSegSession` on `segEditRevision(currentImage(vp), vp)`, which is the same predicate `cacheKey` uses, instead of `segEditorReason`. Alternatively, narrow the comment and the LLD sentence to viewports that can edit. The redraw fix is preferred, and a two-cell editing case with the second cell in Linear would cover it.

## Nitpicks

- **N1.** `page.html:8942`. `staleRetried` lasts for the whole pump run, not for one wanted state. Suppose a pump run continues through `moved()` across a finished edit and then meets a second in-flight edit's refusal. It shows the notice instead of waiting. Landing still repaints through `redrawSegSession`, but the stale notice stays because the edit's own frame is not shown. This needs a second edit to start during one preview round trip, so it is unlikely by hand. Resetting the flag when `wanted` or `key` changes would close it.
- **N2.** `page.html:9090`. The parked pump keeps `mainBusy`, so any navigation on that viewport is deferred until the edit's `/seg-edit` fetch returns. That includes a replacement folder's first draw after `readFolder`. That fetch has no abort or timeout. Against the local server this is a short wait, but the pump now inherits the edit request's liveness.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `segmentation.mjs --editing`, staged page | staged tree | now, 3 runs | 0, 0, 0 |
| `segmentation.mjs` default mode, staged page | staged tree | now | 0 |
| Mutant: retry disabled | staged page with `if (false && ...)` | now, 6 runs (one with probe) | red at 1949 in 4, green in 2 |
| Mutant: `stillVisible() \|\| historyStep` gate restored | staged page | now | 1, AC2 `currentPaint` timeout at 1994 |
| Mutant: both fixes removed | staged page | now | 1, AC1 passed, red only at AC2 line 1994 |
| Probe in the pump catch, fixed page | staged page plus probe | now | `F313PROBE moved=false job=true`, retry path taken |
| `python3 scripts/prose_check.py` | worktree | now | 0 |
| `cmp` page.html against the index after every mutation | worktree | now | identical |

## Not exercised

- cargo test and clippy for `ocelli-folder-viewer`, because the diff changes no Rust.
- `gate viewer-browser`, as the brief directed.
- S1's two-cell Linear case, which was reasoned from the code and not driven.
- A series close or folder replacement while a pump is parked, which was reasoned and not driven.
