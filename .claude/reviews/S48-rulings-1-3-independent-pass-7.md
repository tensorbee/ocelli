# Review pass 7, F-226 back/forward cache amendment (code tree 2d927ec3)

What I ran, all read only. `git write-tree` is 2d927ec3 before and after. guard_probe --only for the four forget probes: all red for their declared reason, 4 controls green, 3.6 s. `guard_census --check-runbook` prints no forget or runbook line. `node --check forget.mjs` passes. The dupscan finds no duplicates (reopenFolderVideo is new). I imported forgetProblems with node -e: folderAnswering false gives its own line, and a missing folderAnswering gives no problem. I checked p7/run.sh against receipts.txt and the seven logs. Every outcome is the one expected. fixed and fixed-again ran on page a9546bda with binary 9cc37e47. The source-line counts tell the builds apart: pump 0 only in m0, reopen 0 in m1 and m3, video 0 only in video-no-reopen. video-no-reopen reads exactly "No DICOM series in that folder. 1 files could not be read.", which is pass 6 D1's prediction.

## Pass 6 findings
- D1 FIXED in code and observed by the probe (page.html:1927-1936). The amendment names the video restore as observed only by the coordinator probe. The runbook limit does not, see N5.
- S1 FIXED (page.html:4997-5003).
- S2 FIXED. A checks reply in flight at pagehide comes back under the old generation, reaches `continue`, and stops at the new `!openFiles.has(file)` break (:11938). The ensureFile reorder (:4441-4442) also refuses any direct asker. The pumpChecks comment names the wrong hazard, see N2.
- S3 FIXED. The pump comment (:6173-6181), the forget.mjs comment (:574-579) and the amendment's second paragraph now name the aborted signal that is never renewed.
- N1 FIXED. N4 FIXED.
- N2 PARTLY FIXED. folderAnswering is recorded, but the line it feeds cannot be reached in the hang it names, see N4. The beacon-count residual is unchanged: m0's log still prints "answered by 1 beacon replies, not 2". It may be the "restore-case count nit" that CURRENT_SPRINT says was declined, but the run record it cites is not tracked, so I could not check.
- N3 PARTLY FIXED, see N7.

## Answers to the five questions
1. The ensureFile reorder is safe. openFiles is assigned only in beginOpen (:4416), from readFolder's own list (:4989), and synthetic Files go through readFolder too. I checked all 21 callers:
   - The caller sites at :1666, :1691, :4502, :4524, :5850, :6465, :8435, :8516, :9626, :10013, :11812 and :11997.
   - recoverVideoFile checks openFiles itself first (:1660). videoConsumer reads filePosts directly when it may not re-post.
   - Waveform files and folder documents belong to the same open. readDocuments and Load marks read bytes in the page and call no ensureFile.
   - askMeasure, askHistogram (already gated at :11799), fetchValue, fetchRegion, refreshFrameWindows, postPreview, postHeaders and fetchChecks all ask for an image of the current open.
   - The changed-file path throws changedError before either test.
   - Remote displays stop on remoteOwns.
   readFolder resets the viewports before beginOpen, so no image of an earlier open is still shown when the set changes. The only behaviour that changes is for a left or earlier open. A posted "" id there used to send the whole body, and now it is refused, which is what the F-226 contract requires. One lookup still bypasses the refusal: heldId (:6448-6450). It posts nothing, and its 410 re-post meets the refusal, see N3.
2. A client close still in flight does not race the reset, because close() is synchronous for its own state. A load that is still pending is a different matter, see N1. A separate, deeper dependency is S1.
3. No. Every abort of mainAbort on a viewport that still needs a draw is renewed synchronously before the pump's catch can run: showIndex aborts at :5979 and renews at :6020 with no await between. The early return at :5982 has no image to draw. showLocalWaveform, the hidden-video branch, the layout hide and resetViewports each bump loadToken or rebuild the record, so moved() fires first. remotePrepareActivation aborts without renewing, and remoteOwns already stopped that pump. Re-asking with an aborted signal always fails at once, so the new arm only turns a no-op or a spin into a stop.
4. Neither case is stranded. checks.due is a single slot. Any new due calls pumpChecks, and the in-flight loop re-reads due after its reply. A restore runs resetChecks in readFolder and shows its file again through its own timer. An open that never left keeps its file in openFiles.
5. The probe is sound for what it claims. resetViewports applies a blank record with Object.assign (:7929), so the restore clears paintedImage anyway. Nulling it before the pageshow only stops a pre-hide paint from satisfying `drawn()` on a page that never reaches readFolder. The probe compares the status line with the fresh open's and builds its binary from the page under test. It does not exercise a video import still pending at the pagehide (N1). The amendment is accurate on mechanism and receipts, with the residuals in N7.

## New findings

S1. **Smell.** page.html:1931-1936 (reopenFolderVideo) against the invariant stated at :1559-1560, "One manager per PAGE_TOKEN ... keeps all nine issue high-water marks".
- The restore builds a second FolderVideoPage under the same PAGE_TOKEN, whose per-cell issue counters restart at 0 (video-folder-page.ts:155-157, 171-174).
- The server refuses any want or release below a slot's high-water mark as video-stale 409 (held.rs:1593-1597, 1627). video-folder-page.ts:114 maps that to code 16.
- The restore works only because the pagehide beacon's forget_page reaches forget_ids, whose prune_video_slots drops this page's slot record once it holds nothing (held.rs:2491-2526, 2368-2396). Nothing in the page, its comments or the amendment says the reopen depends on that.
- Scenario: the beacon is not delivered. page.html:1911 ignores sendBeacon's result. Or one of the closed client's /video-release POSTs (video-folder-page.ts:516-520, sent from a microtask after the beacon) is handled after the restore's first re-post. Either way the old marks stay above the new client's issues, so every restored video want in that slot is refused as stale and the restored video does not draw.
- Fix: carry the marks across. One way is a FolderVideoPage method that reopens a closed manager and keeps its #cells issues, which also keeps the stated invariant. At minimum, correct :1559-1560 and the reopen comment to name the dependency on the beacon's prune, and add it to the amendment's limits.

N1. **Nit.** page.html:1569-1580. The import continuation is not tied to its own load. Scenario: the first video file's import is still pending at pagehide, so folderVideoClient is null and nothing is closed. pageshow then resets folderVideoClosed, folderVideoLoad and folderVideoClient. The old continuation then runs with folderVideoClosed false, builds a client, stores it in folderVideoClient and hands it to the cut-short readFolder, which drops it on its generation check. In the usual first-in, first-out order the new load overwrites it, and one idle manager leaks unclosed. If the order were ever reversed, forgetVideoIds and releaseVideoCell would reach the orphan while describe and render use the other. Fix: `const load = import(...).then((m) => { const c = new m.FolderVideoPage(...); if (folderVideoClosed || folderVideoLoad !== load) { c.close(); throw abortError(); } folderVideoClient = c; return c; }); folderVideoLoad = load;`.

N2. **Nit.** page.html:11935-11938. The pumpChecks comment says asking again "would loop without yielding". It cannot: a refused ask returns null under the same generation and the loop breaks (:11943-11946). Before the reorder, a stale id produced a 410 and a body post, and the reply was stored. The real case is a reply from before the pagehide coming back under the old generation and reaching `continue`, which is pass 6's S2. The break is belt and braces beside the ensureFile reorder. Fix: name that case in the comment.

N3. **Nit.** page.html:4439-4440, and the amendment's "so no late asker takes an id the beacon has forgotten". heldId (:6448-6450) still returns a forgotten filePosts id to askSeriesWindow after pagehide. That sends `POST /series-window` with stale ids. It posts no file, because its 410 re-post goes through ensureFile and is refused. Fix: narrow both texts to "ensureFile hands out no forgotten id", or put heldId behind the same refusal.

N4. **Nit.** forget.mjs:554, :179-181, the residual of pass 6's N2.
- After `folderAnswering` is false nothing returns early. The pageshow dispatch and `drawnAgain` time out, then `page.locator("#source-synthetic").click()` times out after 30 s and observeRestore throws. So "the page stopped answering at the folder's pagehide" is never printed in the hang it names, and the run fails as a thrown error.
- `=== false` also passes a result that lacks the field (checked with node -e).
- Fix: return early on a false folderAnswering, as the synthetic branch does. Refuse with `restore.folderAnswering !== true`.

N5. **Nit.** docs/runbooks/guard-verification.md:940, the forget.mjs limit. It does not say that the restore case holds no video file, so a folder video's restore is observed only by an untracked probe. Pass 6 D1 asked for this in the runbook limit as well as the amendment, and the runbook is unchanged between 8162bacc and 2d927ec3. Fix: add the sentence the amendment's limits already carry.

N6. **Nit.** CURRENT_SPRINT.md:353-354 says the page re-opens what "it last drew". restoredSource is set when readFolder begins (page.html:4987), and README.md:348, use.html:906 and the amendment say "last began reading". A folder that found no series, or was cut short, is still restored. Fix: "last began reading". The note's totals are correct: passes 1 to 6 sum to 8 defects, 22 smells and 26 nits.

N7. **Nit.** The amendment, the residual of pass 6's N3, plus its limits.
- It still says "a renderer measured at 101.8% CPU", which p5/repeat.txt records as a hand observation.
- "A suite run that hung for hours" cites p5/repeat.txt, which shows a 300 s cap and a stop at 1:48. The hours are in p5/receipts.txt, started 22:31Z, with fixed.log last written at 05:23. That file is not cited.
- "Three limits stand" leaves out that the pumpChecks break and the ensureFile reorder are observed by no case and no mutation. m0 also removes both arms of the pump break together, so neither arm is shown to be needed on its own.
- Fix: say "observed", cite p5/receipts.txt for the hours, and add the unobserved checks and ensureFile changes to the limits.

Counts: D 0, S 1, N 7.
