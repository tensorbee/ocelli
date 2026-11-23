# S48 final whole-sprint review, pass 5

**Reviewed**: `sprint/s48` HEAD `e358faa6` plus the uncommitted fix round. The pass is limited to the GLM round that answered pass 4's N1 to N4 and its test-title note: `scripts/pin_and_size_check.py` `accept_video_budget` docstring, `scripts/tests/test_pin_and_size_check.py` new test, `packages/core/src/video.ts` comment near 3072, `packages/core/src/video.test.ts` comment near 2152 and title at 2131, `docs/sprints/CURRENT_SPRINT.md` spacing near 270 to 297, and the `page.html` comment at `:12665-12673`.
**Diff hash**: `git diff | shasum -a 256` was `26561782f2bba194505c15f74144838f69c30e4af92cf0fc25373290c97e57a3` at the start, after the revert, and at the end. Pass 4 ended at `f9dc5d81`.
**Author / reviewer**: GLM wrote the fixes. This pass is a Claude microscope subagent that wrote none of them. I was the only process using the tree. The one mutation was applied by an in-place perl edit and reverted by the inverse edit. Nothing was staged or committed. No cargo, wasm build or browser suite was run.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Pass 4 findings replayed

| Pass 4 finding | Region read now | Verdict |
|---|---|---|
| N1, the sha256 arm had no test and the docstring said the append was unconditional | `pin_and_size_check.py:891-899`, `test_pin_and_size_check.py:685` | Closed. The docstring now says the append is skipped when the last entry already holds the outgoing bytes and sha256. The new test `test_video_accept_appends_when_the_last_history_entry_hashes_differently` has a last entry with equal bytes and digest `"0" * 64`. Deleting the sha256 arm turns it red (MUT-nosha below) |
| N2, "provable only against the name", "provably runs the plain module", the run-on sentence | `video.ts:3065-3082`, `video.test.ts:2147-2154` | Closed. The comment is now split into short sentences. It names the string comparison and says that "under the two-build contract" a different URL makes the fact plain. `git grep "provably not\|provably runs"` finds no hit in either file. I read the comment against the branches at `:3085-3095`: an MPEG-2 UID with no option refuses by name, an MPEG-2 UID starts `mpeg2ModuleUrl` with fact `mpeg2`, another UID with the option gives `mpeg2` on an equal string and `plain` otherwise, and no option leaves `unknown`. Instance and DICOMweb inputs never enter the stream branch, so they stay `unknown`. Every sentence matches a branch |
| N3, "DPR1 and2" at `:287`, `:292`, `:297` | `CURRENT_SPRINT.md:285-298` | Closed. All three read "DPR 1 and 2". `git diff -w --stat` is still 3+/1-, the same as pass 4, so the new edits are whitespace only |
| N4, the `page.html` band comment hid the mechanism | `page.html:12665-12673` | Closed. Executed against the code: `applyGrey` (`:6439-6447`) calls `drawGrey` before `adoptGrey`. `drawGrey` calls `histogramRepaintBand` (`:7343`), which paints from `dragWindow` (`:12521`). The trial commit sets `draftWindow = null` (`:8582`). `dragWindow` (`:13024-13027`) reads `draftWindow`, then `shownWindow`, then `overrideWindow`. `adoptGrey` writes `shownWindow` only afterwards (`:6475`). So the band is drawn at the previous window until the repaint, which is what the comment now says |
| Test-title note, `video.test.ts:2131` "the mpeg2 option ignored" | `video.test.ts:2131-2143` | Closed. The title now ends "ignored at the start", and the assertion is only the start URL |

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npx vitest run packages/core/src/video.test.ts examples/folder-viewer/src` | fix tree | now | 0, 9 files, 762 passed |
| `python3 -m unittest scripts.tests.test_pin_and_size_check scripts.tests.test_guard_catalogue` | fix tree | now | 0, 132 tests OK (pass 4 saw 131, and the round added one). The `FAIL: wasm path scan` lines are the deliberate negative controls |
| MUT-nosha: the `or last.get("sha256") != outgoing.get("sha256")` arm deleted | fix tree | now | 64 run, 1 failure: `test_video_accept_appends_when_the_last_history_entry_hashes_differently`. Reverted, hash back to `26561782` |
| `python3 scripts/guard_census.py` | fix tree | now | 0. 1742 refusals in 103 files, all claimed, 0 watched by nothing |
| `prose_check`, `backlog_check`, `deviation_check`, `gen_sprint_plan --check` | fix tree | now | All 0. 1977 files clean. 311 F-IDs, 206 done. 35 deviations. 275 planned F-IDs |
| `git grep` for "outgoing measurement", "mpeg2 option ignored", "provably not", "provably runs" outside scratch | fix tree | now | Only the qualified title at `video.test.ts:2131`, the comments in N1 below, and `scripts/corpus_check.py:6`, which is unrelated |

## Defects

None.

## Smells

None.

## Nitpicks

- **N1.** `scripts/pin_and_size_check.py:916-918`: the inline comment above the history code still says "the outgoing measurement joins the history as its newest entry" with no exception. The N1 comment twelve lines below and the docstring now qualify it, so a reader of the whole block is not misled. Adding "unless the history already ends with it" would make it exact.
- **N2.** `docs/sprints/CURRENT_SPRINT.md:94` reads "DICOM count1 and CineRate7". It is the same glued-number form as the DPR lines. It is unchanged from HEAD and was outside both lists, so the earlier classifiers missed it. The spaced form is "count 1 and CineRate 7".

## Verified clean

- Each region the round named now reads the way pass 4 asked, and nothing else in those files contradicts pass 4's record.
- The new comments in `video.ts`, `video.test.ts` and `page.html` were checked against the branches and call order they describe, not against each other.
- The new test goes red when the code it protects is removed.
- The `CURRENT_SPRINT.md` change is still whitespace-only apart from the F-270 sentence that pass 3 already checked.

## Limitations and handoff

- No cargo, wasm or browser suite ran. The `page.html` and `video.ts` changes are comments only. No real `pkg-video` was rebuilt or accepted.
- The census was not re-run under a census mutation, because this round did not touch a refusal site.
- The pass is bounded to this round. It is clean on defects and smells. The sprint-scope review record and `gate --sprint` on this tree still belong to the coordinator.
