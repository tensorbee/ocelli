# S48 final whole-sprint review, pass 3

**Reviewed**: `sprint/s48` HEAD `e358faa66b8b8f91e5a9ffd43eae4bf65061431a` plus the uncommitted fix round (24 modified paths, nothing staged). The pass is limited to the two GLM rounds made after the pass 2 records, prose and code.
**Diff hash**: `git diff | shasum -a 256` was `59cdf18b7cea0d48ce9398a4344e35f207ac11aae479f27aee76ff7317816d46` at the start, after every revert, and at the end.
**Author / reviewer**: GLM wrote the fixes. This pass is a Claude microscope subagent that wrote none of them and none of the earlier records. I was the only process using the tree. Every mutation and temporary case was applied by edit or by copying back a saved original, then reverted, and the hash was checked again. Nothing was staged or committed. No cargo, wasm build or browser suite was run.
**Result**: 1 defect, 2 smells, 5 nitpicks

## Pass 2 findings replayed

| Pass 2 finding | Trigger replayed | Verdict |
|---|---|---|
| Prose D1, guards gate red | `python3 scripts/guard_census.py` | Closed. Exit 0, `pins` recorded at 104. `--check-runbook` exits 0. The 1347-line runbook diff is renumbering plus one row: with the row numbers stripped, the old and new row sets differ only by `pins.video-ceiling-bytes` |
| Prose D2, F-286 and F-287 called benchmark follow-ups | `BACKLOG.md:67-69` against rows `:409`, `:410` and `allocation.json` | Closed. Both are E19 hardening rows, P1, with no sprint. F-288 is S49 |
| Prose D3, wave rows on two bases | Recomputed from `allocation.json` | Closed. S47 is F-204, F-205 and F-235, 3 stories and 7w. S48 is F-202, F-241, F-242, F-245 to F-250, F-263 and F-265, 11 stories and 58w. S49 is 10 and 40, and S50 is 7 and 30 without F-276. All four rows now leave out F-266 to F-282 and nothing else. The deliverable cells match the stories. See N3 |
| Prose D4, CHANGELOG video bullet limits | `CHANGELOG.md:738` against README `:333-334` and BACKLOG statuses | Closed. The MONOCHROME2 sentence and the in-progress sentence are present. F-241 and F-242 read `in-progress` |
| Prose D5, CLAUDE.md attribution | Script over `corpus/manifest.tsv` and `registry.rs:568-597` | Closed. 145 rows and 25 distinct syntaxes: 19 image and 6 video. "Some of its sixteen" holds. The test asserts 19 and 16, so "both registry counts asserted" holds |
| Prose D6 / code D1, accept copies old provenance | Driver below | Closed. See the accept driver row. N1 is a residue |
| Prose S1, F-270 carry reason | `git branch -v`, `git merge-base --is-ancestor`, per-file comparison | Closed. `work/f-270-candidate` is 9abe766f and is not an ancestor of HEAD. None of the candidate's non-doc files is byte-identical in the tree, so "No F-270 code is in the S48 tree" holds |
| Prose N1, LLD index rows | `docs/lld/README.md` codecs, corpus and benchmarks rows against each header | Closed. Every row matches its header |
| Prose N2, glued numbers | `CURRENT_SPRINT.md:80-118` | Mostly closed. See N2 |
| Prose N3, CLAUDE.md line width | awk over `CLAUDE.md` | Closed. No line over 80 columns in `:183-212` |
| Prose N4, duplicate CHANGELOG sentence | `CHANGELOG.md:739-740` | Closed. Line 740 no longer repeats it |
| Code S1, `check_video_size` docstring | `pin_and_size_check.py:841-842` | Closed. It now says the budget is re-baselined only by `--accept-video` |
| Code N1, page.html repaint comment | `page.html:12665-12671` against `applyGrey` `:6439-6447`, `drawGrey` `:7331-7344`, `adoptGrey` `:6475` and `:6527`, and `dragWindow` `:13023` | Closed. The order it describes is the order in the code. See N5 |
| Code N2, plain-module refusal through `loadVideo` | New case at `video.test.ts:2146` | Closed for the plain branch. See S1 for the two branches next to it |

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 -m unittest scripts.tests.test_pin_and_size_check scripts.tests.test_guard_catalogue` | fix tree | now | 0, 130 tests OK. The `FAIL: wasm path scan` lines come from the deliberate negative controls |
| `npx vitest run packages/core/src/video.test.ts examples/folder-viewer/src` | fix tree | now | 0, 9 files, 760 passed |
| `python3 scripts/guard_census.py` | fix tree | now | 0. 1742 refusals in 103 files, all claimed, and 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | fix tree | now | 0 |
| `python3 scripts/guard_probe.py --only pins.video-ceiling-bytes` | fix tree | now | 0. Red for its declared reason, control green |
| Mutation M1: the refusal condition at `pin_and_size_check.py:875` prefixed with `False and` | fix tree | now | Probe exit 1, HARNESS: "got the exit status it wanted, but not at the declared refusal". `test_video_size_refuses_a_record_whose_ceiling_bytes_disagrees` FAILs. The census stays 0, as expected, because the site is still present |
| Mutation M2: the `problems.append(...)` refusal block deleted | fix tree | now | Census exit 1: "catalogue entry `pins` shrank from 104 refusal site(s) to 103" |
| Accept driver: `accept_video_budget` with `VIDEO_PKG` and `VIDEO_BUDGET` patched to a scratch copy of `ci/wasm-video-size.json`, plus a 3,000,000-byte module and a 10-byte stray `.wasm` | committed record | now | Returns []. Top-level keys are `bytes`, `tolerance`, `ceiling_bytes` (3150000), `note`, `artifact_sha256` (equal to the large module's sha256, not the stray's), `measured_history` and `previous_record` (equal to the old record). `cause`, `deltas` and `source_provenance` are absent at top level. The old values appear only under `previous_record` and `measured_history`. See N1 for the duplicated history entry |
| Video temporary cases (removed): (a) H.264 stream load with `mpeg2ModuleUrl === moduleUrl`, then an MPEG-2 open. (b) H.264 stream load with no `mpeg2ModuleUrl`, then an MPEG-2 open. (c) MPEG-2 stream load, then a `.101` open | fix tree | now | All three pass. Each posts a second `open` |
| Mutation M3: `moduleUrl === mpeg2ModuleUrl ? "mpeg2" : "plain"` set to `"plain"` | fix tree | now | Only temporary case (a) goes red. The committed suite is 224 of 224 green. See S1 |
| Mutation M4: `else if (mpeg2ModuleUrl !== undefined)` set to `else`, so a stream with no option records `plain` as at HEAD | fix tree | now | Only temporary case (b) goes red. The committed suite is green. See S1 |
| Mutation M5: the same branch set to `"unknown"` | fix tree | now | The new committed case "refuses an MPEG-2 stream open by name on a source a non-MPEG-2 stream load started on a different moduleUrl" goes red |
| `prose_check`, `backlog_check`, `deviation_check`, `gen_sprint_plan --check` | fix tree | now | All 0. 1977 files clean. 311 F-IDs, 206 done. 35 deviations. 275 planned F-IDs |

## Defects

### D1, the `mpeg2ModuleUrl` option doc says the option is ignored for the inputs where the new rule reads it
**Where**: `packages/core/src/video.ts:183-188`, the stream variant of the exported `VideoSourceOptions`, against `:3088-3089`.
**Trigger**: call `loadVideo` with an H.264 stream (`.102`) and `moduleUrl: "/wasm/ocelli_wasm.js"` twice, once with `mpeg2ModuleUrl: "/wasm/mpeg2/ocelli_wasm.js"` and once without it. Then call `open` on an MPEG-2 stream.
**Expected**: the doc says the option is "Required for a `stream` input whose UID names an MPEG-2 transfer syntax, ignored for every other input". So both loads should behave the same.
**Actual**: with the option, `open` rejects before any post with `VideoControlRefused` naming `mpeg2ModuleUrl`. The committed case at `video.test.ts:2146` asserts this. Without the option, the open posts, as temporary case (b) shows. On a non-MPEG-2 stream the option now sets the source's module fact, which is `"plain"` or `"mpeg2"` instead of `"unknown"`. This round introduced the falsehood. At HEAD the sentence was true. It ships in the public type's doc comment.
**Normative contract**: microscope section 3, a false claim in prose. The `open` doc at `:680-697` and the `loadVideo` comment at `:3064-3079` describe the new rule correctly, so the option's own doc contradicts them.
**Smallest fix**: "Required for a `stream` input whose UID names an MPEG-2 transfer syntax. For any other stream it only tells a later MPEG-2 `open` whether `moduleUrl` is that build. Refused when present and not a non-empty string."

## Smells

### S1, the two non-plain stream branches of the new module-fact rule have no committed case
**Where**: `packages/core/src/video.ts:3081-3090` and `video.test.ts`.
**Mechanism**: M3 turns the same-URL branch into `"plain"`, which reintroduces pass 2's unconfirmed concern. M4 turns the no-option branch back to HEAD's behaviour. Under either mutation, every committed video and folder-viewer case stays green. Only my temporary cases (a) and (b) go red. The committed cases cover the plain branch (M5) and the instance route. This round wrote these two branches specifically to change behaviour, and no test records the change. A later simplification to "any non-MPEG-2 stream is plain", which was HEAD's rule, would pass review on a green suite.
**Smallest fix**: commit cases (a) and (b). Each does a `.102` stream load, then an MPEG-2 `open` that resolves, and checks for a second `open` post of kind `stream`. Case (a) uses `mpeg2ModuleUrl === moduleUrl`, and case (b) leaves the option out.

### S2, `VIDEO_ACCEPT_CARRIED_KEYS` is a declaration nothing reads
**Where**: `scripts/pin_and_size_check.py:885-895`.
**Mechanism**: the comment says the tuple is "The one record key an accept carries over" and "the only key the new record inherits". `git grep VIDEO_ACCEPT_CARRIED_KEYS` finds only the definition. `accept_video_budget` hard-codes `measured_history` at `:924-925` and never reads the tuple. Someone who adds `"cause"` to the tuple, trusting the comment, changes nothing and every test stays green. The tuple looks like the control and is not. This is microscope section 4.
**Smallest fix**: delete the tuple and move its comment into `accept_video_budget`. Or make the function iterate the tuple. Do not do both.

## Nitpicks

- **N1.** The first accept on the committed record lists the current measurement twice in the history. The hand-composed history already ends with `{"record": "remapped video, build 10dc3db1", "bytes": 2943774, "sha256": "cc8dd3f9..."}`, and the accept appends `{"bytes": 2943774, "sha256": "cc8dd3f9..."}` again, as the driver output shows. The unit test's old record does not follow that convention, so it cannot see this. Skip the append when the last entry already has the same `bytes` and `sha256`.
- **N2.** `CURRENT_SPRINT.md:107` still reads "coordinator repairs and438 CPU", inside the paragraph this round respaced, and `:85` reads "tree:133". Many other glued numbers remain in the file, for example `:122`, `:124`, `:131`, `:224`, `:262` and `:290`. Those were outside pass 2's list.
- **N3.** `SPRINT_PLAN.md:130` leaves F-281 and F-282 out of the S48 row, which is the basis pass 2 asked for. But `:119-121` names only F-266 to F-280 as outside the wave estimates. A clause like "and F-281 and F-282 the same way" would let a reader derive the row.
- **N4.** `video.ts:3072` says "a different URL is provably not it". The comparison is string equality, so `"./wasm/mpeg2/ocelli_wasm.js"` and its absolute form record `"plain"` and refuse before the post. The two-build contract makes this rare. "Provably" overstates it.
- **N5.** `page.html:12667-12668` says "dragWindow reads shownWindow first". `dragWindow` reads `draftWindow` first (`:13024`). During a committed preset change `draftWindow` is presumably null, so the mechanism stands, but "before overrideWindow" would be exact.

## Neighbouring paths checked

- The probe helper `_disagree_video_ceiling` computes the ceiling as `int(bytes * (1 + tolerance))`, the same expression as `check_video_size` `:857` and the accept `:936`, so its `ceiling - 1` always disagrees by exactly one byte.
- The accept takes its digest from the largest `.wasm`, which is the same module `wasm_bytes` measures. The stray-file case confirms it.
- After the accept, `check_video_size` on the new record reports only the absent `.d.ts`, which the scratch package lacks. The ceiling check does not fire on a record the accept wrote.
- The instance and DICOMweb option docs (`:200-222`) still say "Never consulted", and that remains true.
- The page.html comment's ordering claim was checked against `applyGrey` → `drawGrey` → `histogramRepaintBand` → `histogramPaintBand` → `dragWindow`, then `adoptGrey` setting `shownWindow` and calling `scheduleHistogram` at `:6527`.

## Limitations and handoff

- No cargo, wasm or browser suite ran, so `histogram.mjs` and `window-link.mjs` were not re-run. The page.html change in this round is a comment only. The closing `gate --sprint` covers the rest.
- No real `pkg-video` was rebuilt. The accept was driven only on scratch copies.
- Next owner: the implementer fixes D1, S1 and S2, and optionally N1 to N5. A fresh pass then reviews that diff before the sprint-scope review is recorded.
