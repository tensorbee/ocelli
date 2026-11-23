# S48 final whole-sprint review, pass 4

**Reviewed**: `sprint/s48` HEAD `e358faa66b8b8f91e5a9ffd43eae4bf65061431a` plus the uncommitted fix round (24 modified paths, nothing staged). The pass is limited to the GLM round that answered pass 3 (D1, S1, S2, N1 to N5): `packages/core/src/video.ts`, `packages/core/src/video.test.ts`, `scripts/pin_and_size_check.py`, `scripts/tests/test_pin_and_size_check.py`, `docs/sprints/CURRENT_SPRINT.md`, `docs/sprints/SPRINT_PLAN.md:119-121` and the `page.html` comment at `:12665-12671`.
**Diff hash**: `git diff | shasum -a 256` was `f9dc5d819a0578e4864dc1e72de51c06eb3c15d9697a9844cd00a517111c39f1` at the start, after every revert, and at the end.
**Author / reviewer**: GLM wrote the fixes. This pass is a Claude microscope subagent that wrote none of them and none of the earlier records. I was the only process using the tree. Every mutation was applied by an in-place perl edit and reverted by the inverse edit, and the hash was checked after each group. Nothing was staged or committed. No cargo, wasm build or browser suite was run.
**Result**: 0 defects, 0 smells, 4 nitpicks

## Pass 3 findings replayed

| Pass 3 finding | Trigger replayed | Verdict |
|---|---|---|
| D1, `mpeg2ModuleUrl` doc says the option is ignored | `video.ts:182-189` against `:3083-3092` and `open` `:721-729` | Closed. The doc now says that for any other stream the option only tells a later MPEG-2 `open` whether `moduleUrl` is that build. I ran the three cases through the committed suite: a different URL refuses before the post, the same URL posts, and no option posts. That is what the sentence says. The instance and DICOMweb docs still say "Never consulted", and that is still true |
| S1, the two non-plain branches had no committed case | Mutations M-a to M-c below | Closed. Each branch now has exactly one committed case that goes red |
| S2, `VIDEO_ACCEPT_CARRIED_KEYS` read by nothing | `grep -rn VIDEO_ACCEPT_CARRIED_KEYS scripts` | Closed. No hits. The comment now sits in `accept_video_budget` `:906-915`, above the code that carries `measured_history` |
| N1, duplicate history entry | `pin_and_size_check.py:917-927`, new test `test_video_accept_does_not_repeat_the_outgoing_measurement_in_history` | Closed. Forcing the append (`if (True or last is None`) turns the new test red. See N1 below for the remaining condition |
| N2, glued numbers | Whitespace-only classifier over `CURRENT_SPRINT.md`, HEAD against the tree | Closed for `:85` and `:107` and the listed lines. See N3 for the remainder |
| N3, SPRINT_PLAN F-281 and F-282 basis | `SPRINT_PLAN.md:121`, `allocation.json`, `BACKLOG.md:407-408` | Closed. The sentence now ends "and F-281 and F-282 are filed beside them the same way". Both are E19 rows scheduled S48, and the S48 wave row leaves them out, so the reader can now derive the row |
| N4, "a different URL is provably not it" | `video.ts:3072-3076` | Partly closed. The comment now names the string comparison. See N2 |
| N5, `dragWindow` reads `shownWindow` first | `page.html:12667-12668` against `dragWindow` `:13023-13026` | The literal text is now true, but the fix took the other option and the mechanism is now hidden. See N4 |

## Acceptance challenged

- The module-fact rule has four outcomes: an MPEG-2 stream gives `mpeg2`, the same URL gives `mpeg2`, a different URL gives `plain`, and no option gives `unknown`. I mutated each one on its own. In each case the expected wrong behaviour was that an MPEG-2 `open` either posts when it should refuse or refuses when it should post, and exactly one committed case caught it.
- I read the new option doc together with `open` (`:680-697`), `#moduleFact` (`:439-450`) and the `loadVideo` comment (`:3065-3079`). All four now describe the same three-valued rule.
- I checked the accept dedup against the shape of the real committed record. That record's last history entry has a `record` label as well as `bytes` and `sha256`. The comparison reads only `bytes` and `sha256`, so the label does not stop the match.
- I separated the `CURRENT_SPRINT.md` changes into whitespace-only hunks and content hunks, then compared the hash, path, line-reference and ID tokens before and after.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npx vitest run packages/core/src/video.test.ts examples/folder-viewer/src` | fix tree | now | 0, 9 files, 762 passed (pass 3 saw 760, and the round added two cases) |
| M-a: `moduleUrl === mpeg2ModuleUrl ? "mpeg2" : "plain"` set to `? "plain" : "plain"` | fix tree | now | 1 of 224 failed: "posts an MPEG-2 stream open ... when both options name the same moduleUrl" |
| M-b: the same expression set to `? "mpeg2" : "unknown"` | fix tree | now | 1 of 224 failed: "refuses an MPEG-2 stream open by name ... started on a different moduleUrl, before any open posts" |
| M-c: `} else if (mpeg2ModuleUrl !== undefined) {` set to `} else {` | fix tree | now | 1 of 224 failed: "posts an MPEG-2 stream open ... started with no mpeg2ModuleUrl option" |
| M-d (extra): the MPEG-2 stream branch's `moduleFact = "mpeg2"` set to `"plain"` | fix tree | now | 1 of 224 failed: "keeps accepting a second MPEG-2 stream on a source the load started on the mpeg2 module" |
| `python3 -m unittest scripts.tests.test_pin_and_size_check scripts.tests.test_guard_catalogue` | fix tree | now | 0, 131 tests OK. The `FAIL: wasm path scan` lines are the deliberate negative controls |
| MUT-skip: dedup condition prefixed with `True or` | fix tree | now | 1 failure, `test_video_accept_does_not_repeat_the_outgoing_measurement_in_history` |
| MUT-nosha: the `or last.get("sha256") != outgoing.get("sha256")` arm deleted | fix tree | now | 63 of 63 OK. See N1 |
| `python3 scripts/guard_census.py` | fix tree | now | 0. 1742 refusals in 103 files, all claimed, 0 watched by nothing |
| `prose_check`, `backlog_check`, `deviation_check`, `gen_sprint_plan --check` | fix tree | now | All 0. 1977 files clean. 311 F-IDs, 206 done. 35 deviations. 275 planned F-IDs |
| `CURRENT_SPRINT.md` HEAD against the tree: `git diff --stat` 24+/22-, `git diff -w --stat` 3+/1- | fix tree | now | The only change that is not whitespace is the F-270 carry sentence at `:194-196`, which pass 3 already checked. Every other replaced hunk is identical once whitespace is removed |
| Token comparison over the same pair (hex runs, paths with `:line`, `:N` refs, F-, D-, S-IDs, `a/b/c` triples) | fix tree | now | Every lost token is a glued form whose spaced form was gained: `recorded63a4` to `63a4`, `candidate56769be3` to `56769be3`, `page1132`, `and438`, `bounded32`, `and349`, and `tree:133` to `tree: 133`. `git cat-file -t` gives `tree` for both `63a4a0b3` and `56769be3`, so both hashes are intact. `tree:133` was a count, not a line reference: 74 + 59 = 133 views. `87/128/87` is unchanged |

## Defects

None.

## Smells

None.

## Nitpicks

- **N1.** `scripts/pin_and_size_check.py:924-927`: no test covers the `sha256` arm of the dedup condition. With that arm deleted (MUT-nosha), all 63 tests pass. The failing case is a rebuilt module with the same byte count and a different digest. Under bytes-only matching, its outgoing entry would be dropped from the history. That is rare, and the record is provenance, not pixels. The smallest fix is a case whose last history entry has equal `bytes` and a different `sha256`, asserting that the history gains the outgoing entry. The docstring at `:893-894` also still says the accept "appends the outgoing measurement" with no exception. "unless the history already ends with it" would be exact.
- **N2.** `packages/core/src/video.ts:3072-3074` still says "its fact is provable only against the name" and "a different URL is not it". The added clause "which the check sees by comparing the URL strings the caller supplied" now names the mechanism, so a reader can work out the relative-against-absolute case. The test comment at `video.test.ts:2152` still says "provably runs the plain module". The sentence at `:3071-3079` is one long run-on clause chain. Splitting it would help.
- **N3.** `CURRENT_SPRINT.md:287`, `:292` and `:297` still read "DPR1 and2". These are outside pass 3's list. `:96` "Main10" is a profile name, not glue.
- **N4.** `examples/folder-viewer/src/page.html:12667-12669`: "dragWindow reads draftWindow first, so a committed preset change draws the band at the previous window". The first half is now literally true (`:13024`). But the trial commit clears `draftWindow` (`:8582`), so the stale value comes from `shownWindow`, which is read before `overrideWindow` (`:13025-13026`), and the "so" no longer states that. "dragWindow reads shownWindow before overrideWindow" is the exact form. The comment does not change behaviour.

## Outside this round's bound

- `video.test.ts:2131` is titled "... with the plain module URL, the mpeg2 option ignored". The title is unchanged from HEAD (`:2102` there), and its assertion is only the start URL, where the option is ignored. It is not a pass 3 finding and the round did not touch it.

## Verified clean

- The executed claims in the new option doc, the `open` doc, the `#moduleFact` doc and the `loadVideo` comment agree with the code's four outcomes.
- Each of the three non-MPEG-2-stream module-fact outcomes, plus the MPEG-2 stream outcome, is pinned by exactly one committed case.
- The `VIDEO_ACCEPT_CARRIED_KEYS` declaration is gone, and no reader of it is left.
- The accept dedup suppresses only an exact trailing repeat, and the real record's labelled trailing entry matches.
- The `CURRENT_SPRINT.md` respacing changed whitespace only and broke no hash, path, line reference or ID.
- `SPRINT_PLAN.md:121` agrees with `allocation.json` and `BACKLOG.md` for F-281 and F-282, and `gen_sprint_plan --check` is green.
- No user doc (`README.md`, `use.html`, `more.html`) says the option is ignored or contradicts the three-valued rule.

## Limitations and handoff

- No cargo, wasm or browser suite ran. The page.html change is a comment only. No real `pkg-video` was rebuilt or accepted.
- The census was not re-run under a census mutation, because this round did not touch a refusal site.
- The pass is bounded to this round. It is clean on defects and smells, so the bounded loop for pass 3's findings is closed. The sprint-scope review record and `gate --sprint` on this tree still belong to the coordinator.
