# F-310 implementation, review pass 5

Reviewer: independent agent, not the author, fresh to the story.

Tree reviewed: staged `e3b77916aa16bea215b7ec6f148df6105a881aba` on HEAD
`5c7e96cd`. Scope is F-310's compare follow-up, the four browser test files
`compare.mjs`, `header-compare-case-receipts.test.mjs`,
`header-compare-inventory.mjs` and `workflow-coverage.test.mjs`. The staged
`page.html` and `histogram.mjs` belong to another story and were not judged.
The worktree copies of the four files match the index. The canonical index and
worktree were not touched.

**Count: 0 defects, 0 smells, 0 nitpicks.**

## What was executed

| Check | Result |
|---|---|
| `node --test header-compare-case-receipts.test.mjs workflow-coverage.test.mjs` | 41 pass |
| `npx eslint` on the four files | exit 0 |
| Implementer evidence `seg-diag/cmp.{1,2,3}.log` (05:21) and `cmp-fixed.{1,2,3}.log` (05:48), all after the 05:20 edit of `compare.mjs` | 6 runs, swap `1 compare requests, hold answers [200,200]`, AC1 witness `{count:1,changedA:true,changedB:true,gone:[410,410],oneHold:true}`, remote ran, no problems |
| Implementer swap-only mutation `cmp-m2.{1,2}.log` | red, `gone:[null,null]`, the swap problem named |
| Swap harness, below | 4 legal branches accepted, 6 regressions refused |

No browser, Playwright or viewer-browser run, as the lead asked.

## The swap harness

`compare.mjs:319-381` (`compareAnswers`, `holdRoute`, `REHELD`) was copied
verbatim by line range into
`scratchpad/review-F-310-p5/swap-harness.mjs`, with a stub `page` and the
swap predicate of `compare.mjs:688-693`, and fed synthetic route arrays with
prior ids `[B1, A1]` (A side b.dcm, B side a.dcm).

| Route | Verdict |
|---|---|
| both renewals 200, one compare 200, ids unchanged | accept |
| a.dcm's renewal 410 `file-gone`, one post under the hold, B id changed (the unobserved branch) | accept, `gone:[200,410]` |
| b.dcm's renewal 410, A id changed | accept |
| both 410, both posted | accept |
| compare 410 then a retry 200 (pass 4's S1) | refuse, count 2 |
| no `/compare-hold` at all | refuse, `gone:[null,null]` |
| renewal 410 but the id unchanged | refuse |
| renewal 200 but the file posted again | refuse |
| post without the hold header | refuse |
| renewal 410 with an error other than `file-gone` | refuse |

## Pass 4 findings

- **S1, closed.** The swap now runs `holdRoute` against
  `(await pairIds(page)).reverse()`, which is the right order: after
  `choose(a, labels[1])` and the swap pick, A is b.dcm and B is a.dcm. It
  requires one compare answering `[200]`, `oneHold`, every prior id 200 or
  410, and each side's id changed exactly when its renewal answered 410. The
  comment now describes the held route. The pre-F-310 two-request retry is
  refused (harness row 5, and `cmp-m2` shows a hold-less route going red in a
  real run).
- **N1, closed.** The in-flight case now checks every `/file` post of the pick
  answers 200 and carries the first compare's hold and the page token, and that
  exactly two posts follow the 410 response, besides `[[410,"file-gone"],[200,null]]`
  and the retry carrying the same hold. `fetchCompare` (`page.html:17641-17652`)
  deletes both `filePosts` entries on 410, so `compareIds` posts both files
  without a renewal and two is the only correct count.
- **N2, closed.** AC9 remote calls `histogramRetiresA(page)` before the
  composed pick. The predicate names a.dcm's current id inside
  `histogram.committed` (the `histogramToken` first field, `page.html:17988`),
  so it waits for the fact the `gone:[410,410]` expectation depends on rather
  than for time. All six evidence runs reached and passed the remote section.

## Could a regressed product pass

- A server that lets a completed decode retire held bytes makes the
  racing compare answer 410, and the swap's `[200]` answer check refuses it.
- A page that skips the renewal gives `gone` nulls. One that ignores a 200 and
  posts anyway breaks both `oneHold`'s post count and the changed-iff-410 rule.
- A renewal that always answered 410 would pass the swap, but "b against d"
  (`compare.mjs:664-667`) still pins one request on the id the first pair
  held, so the 200 renewal stays covered elsewhere.
- The in-flight post check compares holds to `answered[0].hold` without the
  `compare-<n>` regex. A product dropping the hold everywhere would pass that
  one check, but the first pair's `holdRoute` regex refuses it in the same run,
  so this is not a hole.

## Every swap branch the page can take

`ensureFile` (`page.html:6313`) has three outcomes for each side with a hold.
A posted id gets `renewHold` and answers 200 (kept) or 410 (`filePosts`
deleted, posted again with the hold). An absent id with nothing pending is
posted with the hold. An id whose post is pending waits and renews the new id.
The first two are accepted in every combination (harness rows 1 to 4). The
third, for a.dcm, needs the histogram's own `/histogram` 410 re-post
(`page.html:18286-18299`, posted without a hold) in flight at the pick. That
needs a.dcm's freshly held id to have lost its bytes to some other decode
before the histogram asked, and nothing in the run decodes that id first. If
it ever happened, the hold-less post and `gone[1] === null` fail the check
closed (harness, last row), so it would be a flake, never a false pass. It is
not a finding.

## Challenge the author did not test

The 410 renewal branch of the swap, never observed in a real run, was executed
through the copied `holdRoute` and predicate, with the five regressions beside
it. The receipt and coverage verifiers were exercised by the existing tests
and their new rejection rows.

## Not exercised

No browser run. `holdRoute`'s response-event capture, the in-flight
interception and both histogram waits were judged by reading them against
`page.html` and from the implementer's logs, not by mutating the page.
