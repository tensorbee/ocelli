# F-127 review, pass 5

**Reviewed** staged tree `449985a1970d4620b5c852903d1f74b99bd608b1`
against `094e6ba143097e3a9e5877892cef8d56f56cfef5`. No unstaged or
untracked paths before writing this report. The report is outside the
reviewed tree.

**Author / reviewer** Codex lead / review5. I wrote no implementation.

**Result** 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC5 and AC6 meet the F-280 window commit rule in the local stack.
Returning to a previous filter can produce the same cache key while
an earlier request remains in flight. I held an Off window trial,
let Smooth 100% and then Off draw, and released the trial once as a
success and once as an error. Neither may change the current preset,
paint again or report a stale error. A fresh preset must still work.

I then held a Smooth request through Off and a second Smooth request.
The first reply must be stale even when its filter and frame match.
Only the new request should draw. A subsequent refused Denoise 25%
must retain Smooth and allow a successful retry. As a control, a window
trial held across an ordinary slice move should still commit on the
new frame under F-280.

## Evidence

Darwin arm64, Node 24.13.0.

| Command and selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| git diff --cached --exit-code against supplied tree, git diff --exit-code and git diff --cached --check | Review index | Now | 0 each |
| git diff --stat dc4cf193 449985a1 | Changes from pass 4 | Now | 0, previous review and page.html only |
| node --input-type=module with node:vm | Pinned page functions, two synthetic monochrome frames and deferred fetches | Now | 0, both held window outcomes, both stale render outcomes, refusal, retry and slice move passed |
| Same VM with chooseFilter increment changed from 1 to 0 in memory | Held window and held render challenges run separately | Now | 1 each, both stale requests reported current. Restored source exited 0 |
| node --test examples/folder-viewer/tests/browser/{filter-case-receipts,workflow-coverage}.test.mjs | AC7 and AC8 receipt and catalogue checks | Now | 0, 38 passed |
| Preview and three page suites | Author's s58-window-contract.log | Prior | Author reports exit 0, 196 preview and 303 page tests passed |

## Defects

None found in this pass.

## Smells

None.

## Nitpicks

None.

## Verified clean

The exact guard at `examples/folder-viewer/tests/preview.rs:11470`
matches the staged chooseWindow body. I exercised chooseFilter,
chooseWindow, showIndex, cacheKey, pumpMain, honourOwedDraw and
syncFilter together. The shared windowChoice invalidates old trials
without making a slice move invalidate an ordinary window choice.
The repeated Smooth request drew once. Refusal retained code 612 and
the Smooth selector. Retry drew code 281 and showed strength 25.
The control drew the retained preset on frame 1. The remote branch
returns through its existing owner and batch logic.

## Limitations and handoff

The VM used a recording applyGrey sink, synthetic controls, cache
misses and controlled promises. It checked draw arguments and selection
state. Actual canvas bytes, hardware arithmetic, browser interaction
and remote transport remain covered by separate runs. The pass 4
arithmetic and generated export observations are prior evidence.
The author owns verification of the final staged union.
