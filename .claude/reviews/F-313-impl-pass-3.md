# F-313 review, impl pass 3

**Reviewed**: staged tree `0c3f9aaab5294e1ce915276c406c99ead166d8fe` from `git write-tree` in `/data/projects/ocelli-f313`, HEAD `4b762db2` plus the staged change set. No unstaged tracked changes. As the lead allowed, mutations were applied to `examples/folder-viewer/src/page.html` in that worktree from a scratch copy of the staged file, and each run rebuilt the release viewer. After every mutation the file was restored and `cmp` against `git show :examples/folder-viewer/src/page.html` reported it identical. The release viewer was rebuilt from the staged page at the end and `target/*/incremental` was cleared.
**Author / reviewer**: the author is the F-313 implementer. The reviewer is a fresh, independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents and took no part in passes 1 or 2.
**Result**: 0 defects, 0 smells, 3 nitpicks

## What was checked

- **The arming cannot shorten the bound in a production page.** `SEG_STALE_WAIT_MS` reads `remoteTestTrapArm("ocelli-test-seg-stale-wait")`, which returns `undefined` unless `window.__ocelliTestArming === true` (`page.html:2996-3003`). That global is set only by `ARMING_BOOTSTRAP`, which `serve.rs` injects into the served page only when `test_arming()` is true, and `arming_from_env` accepts only the exact environment value `1` (`serve.rs:1394-1420`). The flag reader at `page.html:1561` and the constant at `page.html:1966` are in the same classic script, in that order, so the flag list exists when the constant is computed. A probe against a viewer started with `OCELLI_TEST_ARMING=0` set a cookie (`OCELLI_TEST_ARMING=1` and `__ocelliTestArming=true`), two request headers, `localStorage` and `sessionStorage` keys, and four query and fragment forms including `?ocelli-test-seg-stale-wait&__ocelliTestArming=true`. Every load read `SEG_STALE_WAIT_MS` as 30000, `window.__ocelliTestArming` as undefined, and the served document carried no bootstrap. Mutating the unarmed value to 1000 turned the test red at `segmentation.mjs:1768`, "an unarmed page keeps the product bound". No gate script or `bin/ocelli.sh` exports `OCELLI_TEST_ARMING`, so the main server the unarmed assertion uses is unarmed in the gate.
- **S1 (pass 2), the timeout branch is now tested.** Removing the `setTimeout` in `segStaleWait` went red (the held reply's `waitForResponse` times out, `segmentation.mjs:1785`). Removing the notice clear went red at `segmentation.mjs:1824` in 2 of 2 runs. AC7's evidence column now names a real test.
- **N1 (pass 2), `moved()` on the timeout path.** Dropping `|| moved()` went red in 2 of 2 runs. The failure surfaces as the `landed` `waitForResponse` timing out at line 1785, because the second refusal under `X-Ocelli-Invert: 1` is never sent, see nitpick N2.
- **Whether the synthetic `invert` write is faithful.** The real invert button calls `showIndex` (`page.html:5637-5639`), which aborts the main signal and ends the wait as `"released"`, so a UI invert never reaches the timeout branch. The non-aborting re-entry paths are `chooseInterpolation`, `honourOwedDraw` and `syncDisplayDraw`, and the window trial raises `windowChoice`. Under the edit overlay a Linear choice is refused before it re-enters, a same-mode Nearest choice fires no `change` event, a Nearest draw is source-sized so `syncDisplayDraw` asks nothing, and a window trial changes `windowChoice` but not the key, so `continue` there re-asks the same key, `staleRetried === key` holds and the same named refusal follows one request later. No real UI action under this fixture produces a key change without an abort, which is what the branch is about. The direct field write is the only way to make the branch's outcome observable, and the plan's AC8 row says so. Accepted as a stand-in.
- **N2 (pass 2), the clear cannot clear a different valid notice by reading.** The clear at `page.html:9098-9103` needs an accepted paint, `segStaleNotice.vp === vp`, a key other than the refused key, and the notice text still equal to the stored refusal text. A later notice from any other writer (`runSegEdit`, export, the editor reason) has different text and survives, and `segStaleNotice` is then dropped. A second cell's own seg-stale refusal replaces `segStaleNotice`, so another viewport's paint never clears it. `readFolder` resets it. The one narrow case is nitpick N1.
- **The AC8 one-second margin.** The window that must fit inside one second is one `waitForFunction` poll plus one `evaluate` round trip, between `vp.segStaleWait` being set and the test writing `invert`. Two runs with eight busy loops pinning all eight cores passed, plus four unloaded runs (about 10 s each). A wait that lapses before the poll sees it fails loudly (the poll hangs), never silently green. I judge 1000 ms robust for this host. The test also asserts the armed value is exactly 1000, so a margin probe at a smaller value could not be run without editing the test.
- **Earlier ACs still hold.** `segmentation.mjs --editing` passed 4 of 4, default mode passed with `{"acquiredOverlay":true,"actions":6}`. The pass 2 mutation set for AC1, AC2, AC4 and AC5 was not repeated because those lines are unchanged since pass 2.
- **Docs.** The LLD paragraph and the `use.html` sentence match the code, including the 30 second unarmed bound and the clear on a later repaint.

## Nitpicks

- **N1.** `page.html:9098-9103`. The clear identifies the stored refusal by its text. A `runSegEdit` refusal of the edit itself with code `seg-stale` produces the identical text through `segEditReply` (`page.html:7293`). If the pump's refusal is still stored for that viewport and the user's next edit is refused `seg-stale`, a later accepted paint under another key clears the edit's own refusal. This needs the page out of step with the session with no edit in flight and then an accepted preview, so it is hard to reach. Setting `segStaleNotice = null` wherever `segNotice` is written would remove it.
- **N2.** `segmentation.mjs:1801`. In `editingStaleBound` the `landed` promise is created before the brush and awaited only after the refusals. When an AC7 or AC8 mutation stops the second refusal, `landed` rejects first as an unhandled rejection. The run is red, but it names line 1785 instead of the missing invert refusal, and the process exits without the `finally`, leaving both viewer processes running. Six leaked viewers from this pass's red runs were stopped by hand. Two older ones started at 18:00, before this pass, were left alone (pids 2471592 and 2473051).
- **N3.** `.claude/plans/F-313-design.md`, AC8 row. "which this fixture does not drive while the edit overlay is shown" is true for a key change but a window choice does reach the pump without an abort. Naming the key change would make the sentence exact.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `segmentation.mjs --editing`, staged page | staged tree | now, 2 runs | 0, 0, about 10 s, `staleBound` `{"bound":1000,"unarmedBound":30000,...}` |
| same, eight CPU busy loops on eight cores | staged tree | now, 2 runs | 0, 0 |
| `segmentation.mjs` default mode | staged tree | now | 0, `{"acquiredOverlay":true,"actions":6}` |
| Mutant `nomoved`: `!== "timeout") continue;` | staged page plus mutation | now, 2 runs | 1, 1, line 1785 timeout |
| Mutant `noclear`: notice clear removed | staged page plus mutation | now, 2 runs | 1, 1, line 1824 `doesNotMatch /seg-stale/` |
| Mutant `notimer`: `setTimeout` in `segStaleWait` removed | staged page plus mutation | now, 1 run | 1, line 1785 timeout |
| Mutant `alwaysshort`: unarmed bound 1000 | staged page plus mutation | now, 1 run | 1, line 1768 "an unarmed page keeps the product bound" |
| Arming probe, viewer with `OCELLI_TEST_ARMING=0`: cookies, headers, storage, four query and fragment forms | release viewer from the staged page | now | `SEG_STALE_WAIT_MS` 30000 in every load, no bootstrap served |
| `cmp` page.html against the index after every mutation and at the end | worktree | now | identical |
| `cargo test -p ocelli-folder-viewer` | worktree | now | 0, no FAILED |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | worktree | now | 0 |
| `npm run lint` | worktree | now | 0 |
| `python3 scripts/prose_check.py` | worktree | now | 0 |

## Not exercised

- `gate viewer-browser`, as the brief directed.
- A margin probe below 1000 ms, because the test pins the armed value.
- N1 was reasoned from the code and not driven.
- The pass 2 mutations of AC1, AC2, AC4 and AC5 were not repeated, because their code and test lines are unchanged since pass 2.
