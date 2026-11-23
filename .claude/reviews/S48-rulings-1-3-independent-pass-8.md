# Review pass 8, F-226 back/forward cache amendment (code tree 96a032b4)

## What I ran
Everything was read only. `git write-tree` gave 96a032b4 before and after.
- guard_probe `--only` on the four forget probes: 4 red for their declared reason and 4 controls green, in 3.5 s.
- `guard_census --check-runbook` prints no forget or runbook line. Runbook :940 carries the catalogue's new sentence.
- `node --check forget.mjs` passes.
- The dupscan finds no duplicates. newPageToken is new.
- page.html sha d6e092de equals p8/page.fixed and the staged index copy.
- p8/run.sh against receipts.txt and the logs: every outcome is the expected one. fixed, video-fixed and fixed-again ran on binary b498c5bf.
- I ran forgetProblems through node -e on the new early-return shape and on a missing folderAnswering. Both give the "stopped answering" line. See N1 for what else they give.

## Pass 7 findings
- S1 FIXED. `PAGE_TOKEN` is renewed before reopenFolderVideo (page.html:1939). The new FolderVideoPage then reads the new token when its import continuation runs (:1584), and ensure_video_slots builds a fresh record for a token with no slots (held.rs:2404-2418). The renewal is observed by no case, and the amendment's limits say so.
- N1 FIXED (:1580-1590). `folderVideoLoad = load` is assigned synchronously after `.then`, so the comparison is sound whether the stale continuation runs before or after a new videoClient().
- N2 FIXED. The comment is now accurate.
- N3 FIXED as narrowed. heldId (:6462) still returns a forgotten id to askSeriesWindow, and no text now claims otherwise.
- N4 FIXED, both halves (forget.mjs:179, :555-560). There is a residue, see N1.
- N5 FIXED (catalogue.py:16978-16982, runbook :940). It is incomplete against the amendment, see N3.
- N6 FIXED. The note's pass count is stale, see N6.
- N7 FIXED. p5/receipts.txt shows the 22:31Z start, p5/fixed.log was last written at 05:23, and p5/repeat.txt line 2 has the 101.8% hand observation. There are four limits now.

## Answers to the four questions
1. **Nothing that read the old token breaks.** PAGE_TOKEN has four readers:
   - countedFilePost (:4489) reads it at fetch time.
   - The pagehide beacon (:1923) reads it at send time.
   - The FolderVideoPage constructor (:1584) captures it, and so does its worker through the tuple's `page` (video-folder.worker.ts:152). The old manager and its workers are closed at pagehide.

   Other places checked:
   - Files posted before the pagehide were forgotten by the T1 beacon. readFolder re-posts every restored file and overwrites its filePosts entry (:5057-5058).
   - A `/file` reply from T1 that lands after the beacon is forgotten by id through keepId (:5036-5047, :4479), which does not depend on the token.
   - `/held` (serve.rs:996-1016) has no per-page accounting.
   - The remote route never reads the token.
   - The suite only tests that a beacon body begins with "page " (forget.mjs:504-507), with no token match.

   One trade is not recorded, see N5.
2. **Yes, the token is renewed before any post.** remoteRelease runs first and sends no token. Its showIndex and scheduleHistogram meet ensureFile's empty-openFiles refusal, or folderVideoClosed, and post nothing. The renewal at :1939 is synchronous and comes before reopenFolderVideo and reopenSource, and every restore post goes through countedFilePost after beginOpen.
3. **The N1 comparison leaks nothing.**
   - A stale client is built and closed with every cell at issue 0. release() returns Promise.resolve() with no network (video-folder-page.ts:494), and close() sends nothing.
   - The only receivers of the AbortError are callers that called videoClient() before the pagehide, and before the fix they already got AbortError when folderVideoClosed was true. readFolder's worker catches it as `failed` and then exits on the generation check.
   - The load promise is returned to its caller, so its rejection is handled.
4. **Partly.** Here the early return gives `synthetic: null`, and forgetProblems reports that as "the synthetic study's restore was not observed", which is true. The folder-level fields are another matter, see N1.

## New findings

N1. **Nit.** forget.mjs:555-560 against forgetProblems :164-183.
- The early return fills afterHide, afterShow and reposts with 0 and drew with false, which gets past the typeof guard. forgetProblems then prints measurements that were never taken. Observed with node -e:
  - "after the pagehide GET /held counted 0, not the second page's 5"
  - "the persisted pageshow re-posted 0 of the folder's files, not 2"
  - "after the pageshow GET /held counted 0 ..."
  - "no preview of the restored folder drew again"
  - "... 0 beacon replies, not 2"
- No census was read and no pageshow was dispatched, so these lines are false next to the one true line.
- The synthetic branch avoids this with its `else if (!synthetic.answering)` chain. The folder level has no such chain.
- Fix: when `restore.folderAnswering !== true`, push that line and skip the measurement checks. Or return `null` for the fields that were not measured and give that shape its own branch.

N2. **Nit.** page.html:1283-1289. Two comments are stacked on newPageToken. The old one says "This page load's token ... sent with every /file post", and a second starts again with "A page load's random token". Fix: merge them into one comment that says the token is replaced on a persisted pageshow.

N3. **Nit.** catalogue.py:16974-16982 and runbook :940 against the amendment's "Four limits stand". The catalogue limit leaves out that no case observes the new token. It also leaves out that the pump mutation removes both arms of the stop together, so neither arm is shown to be needed on its own. The two records of one limit set disagree. Fix: add both clauses to the catalogue limit and regenerate the runbook.

N4. **Nit.** docs/lld/cache.md:342-344 says "Each page load makes a random token ...". It says nothing of the restore taking a new one, and it has no back/forward cache text at all. The LLD is the as-built record of the token contract. Fix: add one sentence. A persisted pageshow takes a new token before it re-posts, and the reason is the per-page video high-water marks (held.rs:1593-1597).

N5. **Nit.** The amendment says the restore "depends on no delivered beacon". That holds for the video marks. It is now less true for reclaiming memory.
- Before this change, if the first beacon was lost, the next pagehide's `page T` beacon would forget T1's pre-restore ids as well, because the token was the same.
- Now a lost T1 beacon leaves those ids, and the pages entries for them, to LRU eviction and sweep_pages alone (held.rs:2534-2550, page.html:4406-4407).
- This is bounded by the budget and is an acceptable trade, but it is unstated.
- Fix: narrow the sentence to "the restored video depends on no delivered beacon". Name the reclaim trade in the amendment's limits, or in the newPageToken comment.

N6. **Nit.** CURRENT_SPRINT "Coordination continuation" still says "Six review passes found 8 defects, 22 smells and 26 nits ... All are addressed except three". The note was edited in this round (pass 7 N6) and pass 7's 0/1/7 are now addressed, so the count and the "all addressed" sentence leave out a pass that has been closed. Fix: "Seven review passes found 8 defects, 23 smells and 33 nits", or state the scope as passes 1 to 6.

Counts: D 0, S 0, N 6.
