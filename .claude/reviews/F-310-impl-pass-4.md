# F-310 implementation, review pass 4

Reviewer: independent agent, not the author, fresh to the story.

Tree reviewed: staged `3c85e6e19faf7b8792808d21ac427c532309ac8a` on HEAD
`5c7e96cd`. The delta is the four browser test files that move the compare
browser test onto F-310's hold route. F-310 itself was settled at pass 3 and
was not re-derived. Mutations ran in a `git checkout-index` copy under the
scratchpad, since removed. The canonical index and worktree were not touched.

**Count: 0 defects, 1 smell, 2 nitpicks.**

## What was executed

| Check | Result |
|---|---|
| `node --test header-compare-case-receipts.test.mjs workflow-coverage.test.mjs` | 41 pass |
| `npx eslint` on the four changed files | exit 0 |
| Implementer evidence, `compare-diag/{fixed,staged,final}.*.log` | 11 runs, every witness `{count:1,changedA:true,changedB:true,gone:[410,410],oneHold:true}`, swap 1 request every run |

No browser, Playwright or viewer-browser run, as the lead asked.

## Mutations

| Mutation in `header-compare-inventory.mjs` | Result |
|---|---|
| `heldAgain.count` back to 2 | 4 red |
| `heldAgain.oneHold` false | 4 red |
| witness `requests` accepted whatever it holds | 2 red, the new receipt test and the workflow-coverage rejection |

## The four questions

1. **Each new check certifies F-310's route and none is weaker.**
   - `holdRoute` reads headers from response events, so a cancelled body is still counted. `gone` reads the `/compare-hold` answer for each prior id. `oneHold` needs one well-formed `compare-<n>` and this page's token on every hold, post and compare, every 410 `file-gone`, every post 200, the compare 200, and posts equal to the 410 count. That is `docs/lld/dicom-ingest.md:420-438` and AC18 on the page side.
   - AC1 first pair: the old check was "two requests and b changed". The new one pins one request, both ids changed, both 410 at the hold route, and every request under one hold. Strictly stronger. The pre-F-310 shape (no `/compare-hold`, a compare 410 and a retry) yields `gone:[null,null]` and count 2, so it is refused, and the receipt and coverage tests refuse it by name.
   - AC9 remote: count 2 becomes the full `REHELD` shape. Stronger.
   - "b against d" no longer hides behind `firstPair.length === 2 &&`, so it now runs every time. Stronger.
   - AC11 forget before pick checks `old` is two distinct non-null ids, then `REHELD`, then the painted pair.
2. **The histogram wait only fixes the test's ordering.** `ensureFile` (`page.html:6313`) places or renews the hold through `renewHold` (`page.html:6340`) before `sendCompare`, and `compareIds` (`page.html:17604`) calls it for both sides with `compare-<token>`. A pick before the histogram commits gets a 200 renewal, after which the server keeps the bytes through the decode (AC18's server tests). A pick after it gets a 410 and a re-post under the hold. A pick racing the histogram's own 410 re-post shares the `posting` job and renews the hold on the new id. Every order ends in one compare that answers 200. The wait only decides which of the two legitimate shapes the receipt sees. The token check `startsWith(id + "\0")` matches `histogramToken` (`page.html:17988`), whose first field is the id. A histogram refusal also commits the token, but a's id would then still be held, `gone` would read `[200,410]` and the check fails closed.
3. **"Forget in flight" drives the server's 410 for real.** The route handler intercepts the first `/metadata/compare` after `compareIds` has placed the hold, posts a real `/forget` of both ids from the page, then continues the original request to the server. A forget releases the hold and the bytes (LLD), so the server answers 410 `file-gone`. The check pins answers `[[410,"file-gone"],[200,null]]`, the first request naming the intercepted pair, the retry naming fresh ids and the same hold. This is `fetchCompare`'s retry branch (`page.html:17641-17652`).
4. **Stale and unasserted.** See the smell below. The 200-renewal branch of `renewHold` is exercised by "b against d", which takes one request on ids that are still held.

## Smell

**S1. The swap still allows the pre-F-310 two-request retry.**
- Where: `examples/folder-viewer/tests/browser/compare.mjs:664-674`, in a changed file but outside the hunks.
- Trigger: a regression in which the compare loses a file to a completed decode, which is exactly the defect F-310 fixes.
- Expected: with the hold placed before the compare, the swap sends exactly one compare. The histogram decode of a's id may finish before or after the pick, so the swap is the one place in the run where question 2's user race actually happens.
- Actual: the comment still says "at most one 410 and the one retry", and the check is `> 2`. A compare 410 and retry passes. All 11 evidence runs printed `swap: 1 compare requests`.
- Contract: AC18 and `docs/lld/dicom-ingest.md:420-438`. Question 4: an assertion of something the product no longer does.
- Smallest fix: require `compares.length - swapBefore === 1`, or run `holdRoute` with the prior pair and accept each `gone` entry as 200 or 410, and rewrite the comment to the held route.

## Nitpicks

- **N1.** In AC11 forget in flight (`compare.mjs:768-781`), the retry's `/file` re-posts are not checked for the hold. The forget-before-pick case covers the same `ensureFile` path, so a one-line `oneHold`-style check over `route.slice(sentRouteBefore)` would close it.
- **N2.** AC9 remote (`compare.mjs:1095-1105`) needs a's id retired before the pick, the same ordering the local first pair now waits for. Here it depends on time passing while viewport 0 is active, which is longer than `HISTOGRAM_SETTLE_MS` (300). It fails closed as `gone:[200,410]`, so this is a possible flake, not a false pass. The same `histogram.committed` wait before `setActive(1)` would order it.

## Challenge the author did not test

I fed the old receipt shape `{count:2,changedA:true,changedB:true}` and the variants `gone:[200,410]`, `gone:[410]` and `oneHold:false` to the verifiers through the mutations above and the new tests. Each is refused. Read against `holdRoute`, a `/file` post without the hold, or one more post than 410s, also makes `oneHold` false.

## Not exercised

No browser run, so `holdRoute`, the in-flight interception and the histogram wait were judged by reading them and from the implementer's 11 logs, not by mutating the page.
