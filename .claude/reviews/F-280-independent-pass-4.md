# F-280 independent review, pass 4

Reviewer: Claude (independent, read-only). Subject: tree `12995175` over pass
3's `00069504`, bounded to pass 3's S1, N1 and N2 repairs and the coordinator's
S2 plan amendment. The amendment was read from the index copy of
`.claude/plans/F-280-design.md`. Line numbers are on `12995175` unless they
name the plan, whose amendment shifts pass 3's plan lines by 60.

## Findings

No defects, no smells, no nits.

## The six checks

1. **AC6's aborted half. Repaired.** `window.mjs:1633` to `1640` loops until
   the Node-side `refused` reaches 1 after key 3, and `1645` to `1652` until it
   reaches 2 after key 2, each under an 8000 ms deadline that throws naming the
   missing refusal. Both sleeps are gone. `refused` counts only `/preview`
   requests for the target's file carrying `x-ocelli-window-preset`, so a
   neighbour prefetch cannot advance it. The page's retry loop (`page.html`
   1668 to 1700) reposts only on a 410, and an aborted route is a network
   error, so one commit cannot score both refusals and the second wait is not
   vacuous.
2. **The D9 case. Repaired.** `window-link.mjs:1603` to `1607` loops until
   `ctx.journal.entries.length > mark`, under a 20000 ms deadline that throws.
   The journal pushes an entry on arrival, before the hold decision (`989`),
   and the hold is set after `mark`, so the gate means a request was caught by
   the hold. The WL-R1 wait stays, and its comment now names it the move's
   precondition rather than the terminal event.
3. **auto.mjs. Repaired.** The 400 ms sleep and `beforeCounts` are deleted, and
   `beforeCounts` is gone from the return value. Nothing in
   `frameListTilesRespectSeriesWindowProblems` read it. AC11 carries the
   comment at `1725` naming the cumulative `settledCounts` as the red leg and
   pinning its read after the settle.
4. **Remaining sleeps.** In `observeHeldLinkTargetThenNewer` the new 50 ms
   waits are poll intervals inside deadline loops. The 150 ms at `1626` is the
   unchanged hover settle before `sentenceBefore`. A short settle there leaves
   the hover sentence in the first read only, which the comparison turns red,
   so it cannot decide a green. In `observeFrameListTilesRespectSeriesWindow`
   the 50 ms at `1692` is a poll interval and the 600 ms at `1724` is the
   settle before a negative count that pass 2 allowed. The D9 case has only
   its poll interval.
5. **The plan amendment. Complete and true.** "Lead amendment after
   implementation, 2026-11-20" covers every item pass 3's S2 listed.
   - The five GREEN-on-old supersessions are named: D8 (plan 152), the AC7 row
     (420), the AC13 row's behaviour and RED cells (426) and the sentence at
     437, rewritten as "AC4 and AC3's colour arm are GREEN on both sources".
     - AC15's fault arm names `observeKindTilesAcrossFault` with
     `kindTilesAcrossFaultProblems`, which exist at `window.mjs:2259` and
     `2302` and are wired at `2396` and `2458`.
   - The remote drag arm is recorded, and `page.html:3467` does call
     `remoteChooseWindow`. `chooseWindow` (`8054`) does only the waveform
     refusal before its remote return.
   - Item 4 now reads "Review pass 2 found the residual and no control
     exercises the single-view arm".
   - The OQ4 option (a) ruling matches the page. The skip at `page.html:7007`
     and `7008` requires an equal `paintedKey`, an open file and a file not in
     `changedFiles`. The three resets clear both fields at `7020`, `7093` and
     `7675`. The ruling says it supersedes the AC15 row's "smallest rule" in
     favour of a memo over every caller, and leaves the operator a replacement
     at completion.
6. **Nothing else moved.** `git diff --stat 00069504 12995175` lists the three
   test files only, with 27 insertions and 7 deletions, every hunk one of the
   repairs above. No page, Rust, pin or plan byte moved between the trees. The
   amendment is staged in the canonical index and is not in `12995175`.

## Readiness

`12995175` is ready to compose. No defect, smell or nit remains in the
repairs. One condition: the composition commit must carry the staged plan
amendment with the tree, because the tree alone still holds the five
superseded GREEN-on-old sentences with no amendment beside them.

0D/0S/0N
