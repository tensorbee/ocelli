# S48 final whole-sprint review, pass 2, aspect code fixes

**Reviewed**: `sprint/s48` HEAD `e358faa66b8b8f91e5a9ffd43eae4bf65061431a` plus the uncommitted fix round in `examples`, `packages`, `scripts` and `bin`. `git diff -- examples packages scripts bin | shasum -a 256` was `3fbd123767b2d81f5911eee888431bb5c66017c8ce745162d018fbf0ae6274b7` at the start and is the same at the end. Every mutation and every temporary case below was applied by edit, run and reverted by edit or by copying back a saved original, and the hash was rechecked after each revert. Nothing was staged or committed.
**Author / reviewer**: GLM wrote the fixes. This pass is by a Claude microscope subagent that wrote none of the fixes and none of the pass 1 records. It was the only process building or running browser suites.
**Result**: 1 defect, 1 smell, 2 nitpicks

## Pass 1 findings replayed

| Pass 1 finding | Trigger replayed through the real caller | Adjacent case | Mutation back to HEAD behaviour | Verdict |
|---|---|---|---|---|
| Viewer D1, local waveform keeps the CT graph | `histogram.mjs` `localwf`: the ECG row click while the CT graph stands, then `setActive` onto a waveform cell in 2 by 1. Both clear the canvases and caption, write `Not available on a waveform.` and send no `POST /histogram` | The CT returning to the cell after the waveform re-asks and draws again with an empty note. This is covered twice in the same case, by the series click back and by `setActive(0)` after cell 1 takes the ECG. The re-ask depends on the generation bump in `histogramRefuseWaveform`, because the token carries the generation and `committed` is not cleared | The waveform term in `histogramTarget` (`page.html:12422`) set to `if (false)`. The suite goes red with `Error: the waveform note read` (empty) at `histogram.mjs:1961` | Closed |
| Viewer D2, same-frame switch keeps the old band | `histogram.mjs` `sameframe`: one series in two cells on frame 1, Lung and Soft tissue, then a click back to cell 0. The band moves to Lung's `LINEAR,0.00,83.63`, the bars stay the same and 0 asks go out | The neighbouring single-cell path, see N1 | Removed `histogramRepaintBand()` from the committed-token return (`page.html:12666`). The case goes red, but at its setup check `histogram.mjs:2043` ("the Soft tissue band read LINEAR,0.00,84.48, Lung's read LINEAR,0.00,84.48"), not at the final switch assertion. Instrumented runs explain why, see N1 | Closed |
| Viewer D3, focus change drops the region copy | `window-link.mjs --browser` `region-focus-change`: link on, `/region` held, cell 1 clicked, released. Cell 0 commits `from: "region"`, and cell 1's next preview carries the region pair, reads `manual` and has no preset | Link off, same race. This was a temporary case, now removed. Cell 0 commits `WW 840  WL -380  region`. Cell 1 stays at `WW 300  WL 100  Window 1` with no override and 0 windowed previews | Dropped the `{ wasActive }` argument (`page.html:8807`). `region-focus-change` goes red (the `settle` for cell 1 `manual` times out), and `page-region.test.ts` goes red 2 of 15 | Closed |
| Video D2, MPEG-2 stream refused on an MPEG-2 instance source | `video.test.ts` new case: an instance load with the MPEG-2 `moduleUrl`, then an MPEG-2 stream open, posts a second `open` of kind `stream` | A plain `moduleUrl` instance load followed by an MPEG-2 stream open. This was a temporary vitest case, now removed. It posts, and the worker's code-3 refusal with the Rust sentence ("MPEG-2 video is not decoded in this build, reopen the stream with the MPEG-2 module", `video.rs:181`) rejects as `VideoError` code `Mpeg2` with that exact message. `metadata` is the same object afterwards, because a refusal after acceptance keeps the source (`video.ts` `opened` handler). So it is still refused by name | `this.#moduleFact === "plain"` reverted to `!== "mpeg2"` (`video.ts:720`). The new case and the adjacent case both go red | Closed |
| Video S1, `--accept-video` erases history | `test_video_accept_keeps_the_record_history_and_provenance` and `test_video_size_refuses_a_record_whose_ceiling_bytes_disagrees` | An accept on a record missing the history keys, a driver in reviewer scratch on `{"bytes": 2943774, "tolerance": 0.05}`. It succeeds and writes `bytes`, `tolerance`, `ceiling_bytes`, `note` and `previous_record` only. It invents no history and raises no `KeyError` | `record.update(carried)` set to `pass` gives an ERROR in the keep-history test. The `ceiling_bytes` comparison set to `if False` gives a FAIL in the disagree test | History is now kept. The accept introduces D1 below, and the docstring half of S1 is still open, see S1 below |

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npx vitest run packages/core/src/video.test.ts examples/folder-viewer/src` | fix tree | now | 0. 9 files, 759 passed |
| `python3 -m unittest scripts.tests.test_pin_and_size_check scripts.tests.test_guard_catalogue` | fix tree | now | 0. 130 tests OK. The `FAIL: wasm path scan` lines in the output are printed by deliberate negative controls |
| `node examples/folder-viewer/tests/browser/histogram.mjs` (builds the release viewer) | fix tree | now, at the start and after every revert | 0. Prints `local waveform: click note Not available on a waveform., switch note Not available on a waveform.` and `same frame switch: band LINEAR,0.00,83.63, asks 0` |
| `node examples/folder-viewer/tests/browser/window-link.mjs --browser --viewer target/release/ocelli-folder-viewer` | release viewer built from the fix tree | now, at the start and at the end | 0. 14 cases, `region-focus-change: passed`. The bare `node window-link.mjs` runs only the CPU selftest arm, and it exits 0 too |
| Mutations V1 to V3, S1a, S1b, D1m, D2m, D3m | as in the table above | now | each red as stated, each reverted, and the hash rechecked |
| `moduleFact = "plain"` in the `loadVideo` stream branch (`video.ts:3082`) mutated to `"unknown"` | fix tree | now | No committed case goes red. Only the temporary H.264-stream-then-MPEG-2 case did. See N2 |
| Accept driver over a copy of `ci/wasm-video-size.json` and a 3,000,000-byte dummy `pkg-video` in reviewer scratch | `ci/wasm-video-size.json` at HEAD | now | see D1 |
| Instrumented D2 runs (temporary logging in `histogramRepaintBand`, `histogramPaintBand`, `applyGrey` and the `chooseWindow` commit, all reverted) | fix tree, with and without the D2 repaint | now | see N1 |

## Defects

### D1, `--accept-video` writes the previous artefact's sha256 and build provenance as the new record's own

**Where**: `scripts/pin_and_size_check.py:889` to `:896` (`VIDEO_ACCEPT_CARRIED_KEYS`), `:913` to `:929` (`accept_video_budget`), and the test that asserts the behaviour, `scripts/tests/test_pin_and_size_check.py:630` to `:635`.
**Trigger**: run `bin/ocelli.sh wasm-video` for any new module, then `python3 scripts/pin_and_size_check.py --accept-video` against the committed `ci/wasm-video-size.json`. This is the S49 re-baseline that pass 1 judged likely.
**Expected**: every top-level key of the new record describes the new measurement. The previous record survives under `previous_record`, which the fix already does in full.
**Actual**: the driver accepted a module whose sha256 is `35bce4ea...`. The new record says `bytes: 3000000`, `ceiling_bytes: 3150000`, and also, at top level:
- `artifact_sha256: cc8dd3f9...`, the old module's hash.
- `source_provenance`, which names `release_build 10dc3db1` and the old five-path bridge.
- `deltas`, with `seam_bytes 613009`.
- `cause`, which describes the 613,009-byte Part10 seam delta.

The generic `note` is rewritten, so nothing marks these four as historical. A reader or a later tool that checks the hash sees a record that is quietly false about which artefact it measured. The same four keys already survive correctly inside `previous_record`, so the top-level copies add nothing true.
**Normative contract**: pass 1 S1 asked for the prior record to go into `previous_record`, with the history kept. The file's own convention is that `artifact_sha256` and `source_provenance` sit beside the `bytes` they certify (`ci/wasm-video-size.json` at HEAD).
**Smallest fix**:
- In `accept_video_budget`, carry only `measured_history` forward and append `{"bytes": size, "sha256": <sha256 of the new .wasm>}` to it.
- Keep `previous_record = previous` as it is.
- Either write `artifact_sha256` from the new module or leave it out. Do not copy `source_provenance`, `deltas` or `cause` to top level.
- Change the test to assert that top-level `artifact_sha256` is absent or equals the planted module's hash, and that `source_provenance` is not copied to top level.

## Smells

### S1, pass 1's S1 is half closed: `check_video_size`'s docstring still describes a record that does not exist

**Where**: `scripts/pin_and_size_check.py:841` to `:842`.
**What**: the docstring still says "The budget is the first measurement of the video worker, recorded when the module first built. It is never edited by hand." Pass 1 S1 named this sentence. The committed record has been re-baselined, and the approved F-241 amendment composed it by hand. The fix corrected the sibling comment in `bin/ocelli.sh:834` to `:836`, but not this docstring. The mpeg2 docstring at `:947` to `:948` says the same thing, and it is still true for that record.
**Smallest fix**: reword `:841` to `:842` to say the budget is the recorded measurement, re-baselined only by `--accept-video`, matching the new `bin/ocelli.sh` comment. No test is owed.

## Nitpicks

- **N1.** The D2 repaint also heals a single-cell band lag that existed at HEAD. Here is the mechanism. `drawGrey` repaints the band (`page.html:7343`) before `adoptGrey` writes `vp.shownWindow` (`:6476`), and `dragWindow` reads `shownWindow` before `overrideWindow` and the preset. So a committed preset change draws the band at the previous window. Only the `adoptGrey`, then `scheduleHistogram`, then committed-token return (`:12666`) repaints it at the new window, in the same task. The instrumented mutant shows this: the Lung commit's band paint read `100/101` rather than `-600/1500`. That is why `sameframe` goes red at its setup check under the mutation. The case still discriminates, but the comment at `:12656` to `:12664` says the repaint is for the cell switch only. A later edit that narrows the repaint to `setActive` would silently bring the single-cell lag back, and only this case's setup line would catch it. A comment line saying so would be enough.
- **N2.** The pre-post refusal for a source known to run the plain module is held only by `new VideoSource(worker, false)` unit cases. With the constructor default of `"plain"`, no committed case drives the documented refusal through `loadVideo`. Setting `loadVideo`'s stream-branch fact to `"unknown"` turns no committed test red. The behaviour would still refuse by name (the worker's code-3 sentence), but the error type would change from `VideoControlRefused` to `VideoError`. Worth one case: an H.264 stream load, then an MPEG-2 stream open, asserting `control: "mpeg2ModuleUrl"` and a single `open` post. A related limit: `"plain"` for a stream load assumes the caller's `moduleUrl` is the plain build. That is the documented contract (`use.html:536`), so it is not a finding.

## Neighbouring paths checked

- **`histogramTarget` consumers.** `histogramCommitTarget` and `askHistogram` both refuse `target.waveform`, so a reply in flight when a waveform takes the cell is dropped. The remote branch still runs first, so a remote waveform keeps `HISTOGRAM_REMOTE`. The remote release (`page.html:2232` to `:2234`) and the layout collapse (`:8170`) call `scheduleHistogram`, and they now refuse a local waveform under them by name. `faultShown` on a waveform record fault writes the fault note, and the waveform refusal replaces it on the next trigger. Either sentence is a refusal, so no graph stands.
- **`chooseWindow` callers.** Only `applyRegion` passes `wasActive`. The other twelve callers (`:2796`, `:3743`, `:5584`, `:8301`, `:8475` to `:8477`, `:9252`, `:13553` to `:13564`) pass no `wasActive`, so they keep the entry capture. `remoteChooseWindow` ignores the option, and `applyRegion` refuses a remote cell before it captures anything.
- **Video open routes.** An instance open is never guarded. A DICOMweb load is `"unknown"` (`normalizedInput` is null), a non-MPEG-2 stream load is `"plain"`, and an MPEG-2 stream load is `"mpeg2"`. A supplied `workerFactory` takes the same fact. `git grep decodesMpeg2 startedMpeg2` finds nothing left.

## Limitations and handoff

- The browser suites ran on this machine's headless Chromium. No GPU path is involved in either suite.
- The adjacent cases for viewer D3 and video D2 were temporary edits to `window-link.mjs` and `video.test.ts`, run and then removed. They are not committed regressions, and N2 recommends committing the video one.
- Prose files (README, `use.html`, `more.html`, LLDs) were outside this aspect. The second reviewer covers them.
- Next owner: the implementer repairs D1 and S1, and optionally N1 and N2, and then a fresh independent pass reviews that diff.
