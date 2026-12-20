# F-332 review, pass 1

**Reviewed**: staged tree `db872d4217854c6cedf03939c6f85ae1760fe937` (11 files, 573 insertions, 40 deletions). No unstaged paths were reviewed. `.claude/plans/F-332-design.md` and `.claude/scratch/F-332-progress.md` were read as context, not as reviewed tree content.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 3 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

AC1, AC2, AC3, AC4, AC5, AC6, AC7 and AC9 were challenged against the page functions and the browser case. AC8 is external and was not claimed by the author.

- AC1 and AC2, synthetic CT and a two-file Frame Time fixture. File timing is visible, active and disabled on the synthetic CT, with Custom FPS effective and the slider enabled. On the Frame Time fixture File timing is active and the slider disabled, and the line names 40 ms.
- AC3, cross-file fallback. `fileInterval` returns null across files and `stepInterval` returns `1000 / fps`. The unit case checks that `savePreference` is not called. It does not check that `timingMode` stays File, which D3 records.
- AC4, video. Same-stream interval uses File timing, a cross-stream step falls back to the saved rate.
- AC5, scrubber and counter. The browser case moves the scrubber by pointer and keyboard, and the counter follows.
- AC6, Space and focused controls. Space toggles cine from Image and Compare. The browser case proves Space does not fire while `#fps` holds focus, but it does not prove the range owns its arrow keys, which N2 records.
- AC7, reload. The preferred mode returns to File, `cineFps` is restored from the document and the legacy key, and the Frame Time line returns.
- AC9, mode switch during cine and from Compare. The play token is unchanged, the index does not move backwards, and the Compare switch does not start cine or move the displayed image.
- The approved plan's refusal row for a waveform or remote frame was challenged from source, not from a browser fixture. D1 records the gap.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test -- page-playback page-video` | staged `page.html`, `page-playback.test.ts`, `page-video.test.ts` | Executed now | 2 files passed, 91 tests passed, exit 0. |
| `bin/ocelli.sh test ocelli-folder-viewer play_uses_the_file_frame_time` | staged `preview.rs` and `page.html` | Executed now | Test line `play_uses_the_file_frame_time ... ok`, `1 passed; 0 failed; 195 filtered out`. Pipeline exit unverified because the shell reported an empty `pipestatus` value. |
| `node examples/folder-viewer/tests/browser/playback-timing.mjs` | release viewer, pinned Playwright Chromium, synthetic Frame Time folder and synthetic CT | Executed now | `playback timing: OK`, exit 0. |
| Mutation, `fileInterval` `if (timingMode === "custom") return null;` changed to `if (false) return null;` | isolated `/tmp/opencode/f332-mutation` copy | Executed now | 1 failed, 11 passed, exit 1. Restored copy, 12 passed, exit 0. |
| Mutation, `stepInterval` sets `timingMode = "custom"` before the saved-rate return | isolated copy | Executed now | 12 passed, exit 0. The suite does not guard mode preservation. Restored copy, 12 passed. |
| `#fps` ArrowLeft probe on the release viewer | synthetic CT, Playback ribbon | Executed now | Before `{index:0, fps:"10"}`, after `{index:11, fps:"10"}`. ArrowLeft wrapped the image and did not change the rate. |
| `grep` for `playback-timing` in `bin/ocelli.sh` and `workflow-recipes.json` | staged tree | Executed now | No gate or recipe entry. The script is only named in its own file and the scratch logs. |
| `preview.rs` provider finite guard | `examples/folder-viewer/src/preview.rs:4612-4615` | Read now | `frame-time` is emitted only when `milliseconds.is_finite()`. The offered and sentence predicates cannot diverge through this provider. |
| `fpsInput.disabled` mutation | Prior receipt, `F-332-progress.md` lines 67-69 | Prior receipt | One `page-playback` case failed, then restored. Not re-run in this pass. |

## Defects

### D1, The timing buttons do not refuse on a waveform or remote frame

**Where**: `examples/folder-viewer/src/page.html:5719-5729` (button handlers), `17284-17299` (`syncCineLine` and `timingState`).
**What**: The `#timing-custom` handler sets `timingMode = "custom"` and calls `syncCineLine()` with no waveform or remote-frame guard. On a waveform or remote frame `displayedImage` returns no image, so `timingState` yields `offered: false` and an empty sentence. `syncTimingControls` then marks Custom FPS active and enables `#fps`, and the click changes the preferred mode. The File timing button is disabled with no sentence naming the reason. A later local stack with Frame Time then keeps the custom mode, so File timing is not the default.
**Why it is wrong**: The approved plan's state table says "Waveform or remote frame | Click Play or a timing button | Existing refusal sentence, no local play | Mode and displayed image unchanged". The plan's invariant says "A disabled File timing button always has a sentence that names the reason". `togglePlay` already refuses with "Not available on a waveform." and "Cine play is not available on the remote frame." at `page.html:17139-17141`. The new buttons have no equivalent refusal.
**Evidence**: Source inspection of the handlers and the `displayedImage` null path. The CPU state path is deterministic: `timingState(null, next)` gives `{offered:false, text:""}` and `syncTimingControls` activates Custom FPS. Not browser-reproduced in this pass because no waveform or remote-frame fixture was run. The browser case only covers the local stack and Compare layouts.
**Scope and regression**: The new Custom FPS button is always enabled, so this path is new. The removed `#use-slider` was hidden when File timing was not offered and could not be clicked. Affected consumers are the Playback ribbon on a waveform, the remote frame and any later local Frame Time stack. Smallest meaningful regression: add the existing waveform and remote-frame refusal to both handlers, leave the mode unchanged, and add a browser case on the waveform and remote fixtures.

### D2, The browser evidence is not in the permanent gate and `preferences.mjs` was not extended

**Where**: `examples/folder-viewer/tests/browser/playback-timing.mjs:13-16`, `bin/ocelli.sh:73`, `.claude/plans/F-332-design.md:216` and `:147`, `.claude/scratch/F-332-progress.md:44-46` and `:83-84`.
**What**: The new browser file says it is not part of the named workflow inventory, so `gate viewer-browser` does not run it. The gate list in `bin/ocelli.sh:73` does not name `playback-timing.mjs` and `workflow-recipes.json` has no entry. `preferences.mjs`, which the plan requires to be extended, is unchanged in the staged diff. The script prints `playback timing: OK` and carries no `F262_WORKFLOW_CASE` receipt.
**Why it is wrong**: The plan's Tests table requires "`preferences.mjs` extended and a new `playback-timing.mjs` with case receipts". Step 8 requires updating the browser cases that click `#play`, press Space or read `#fps`. AC8 requires `gate viewer-browser` with the equipped identity to exercise the actual ribbon controls, the scrubber and the counter. A browser file that no gate runs cannot satisfy that. The progress note itself calls this a limitation, which is an undeclared deviation from the approved plan.
**Evidence**: `grep` over `bin/ocelli.sh` and `workflow-recipes.json` found no entry. The staged diff does not touch `preferences.mjs`. The progress note says "It is not yet registered in the named workflow inventory, so `gate viewer-browser` does not run it. `preferences.mjs` was not extended." The plan says the opposite.
**Scope and regression**: AC1, AC2, AC5, AC6, AC7 and AC9 rest on the standalone script only. The required feature profile would pass without exercising the new controls, which is a false green. Smallest meaningful regression: register the case in the gate or extend `preferences.mjs`, add the receipt, then run the equipped gate and record the Chrome 159.0.8154.112 and Quadro P400 identity.

### D3, The mode-preservation invariant is not guarded by a failing test

**Where**: `examples/folder-viewer/src/page-playback.test.ts:162-170`, `examples/folder-viewer/tests/browser/playback-timing.mjs:191-206`.
**What**: The cross-file unit case checks `savePreference` writes but not `timingMode`. The browser case checks the mode after an explicit switch, not after a cross-file fallback step. A mutation that sets `timingMode = "custom"` inside `stepInterval` before returning the saved rate leaves all 12 `page-playback` cases green.
**Why it is wrong**: The plan's invariant says "The effective fallback never writes `cineFps` and never changes the preferred mode". AC3 says a cross-file, cross-viewport or invalid-timing step "uses the saved rate for that step without changing the mode or writing the preference". A wrong implementation that flips the preferred mode on a fallback step would pass the current suite, so the acceptance evidence does not establish AC3.
**Evidence**: Mutation in the isolated copy, `timingMode = "custom";` inserted before the `1000 / fps` return in `stepInterval`, 12 passed, exit 0. Restored copy, 12 passed. The `fileInterval` mutation did go red, so the suite does catch the custom-mode interval rule but not the mode-preservation rule.
**Scope and regression**: AC3 and the plan's invariant. The current code is correct, but the test cannot distinguish it from a wrong fallback. Smallest meaningful regression: assert `timingMode` or the File timing button state after a cross-file and cross-viewport fallback in the unit case and the browser case.

## Smells

None.

## Nitpicks

### N1, Two predicates disagree on a non-finite Frame Time

**Where**: `examples/folder-viewer/src/page.html:17222-17227` (`fileTimingOffered`) and `:17251` (`cineText`).
**What**: `fileTimingOffered` uses `Number(image.info.frameTimeMs) > 0`. `cineText` uses `Number.isFinite(ms) && ms > 0`. A `frameTimeMs` of `"1e999"` gives `offered: true`, File timing active and `#fps` disabled, while the sentence says "This file gives no Frame Time. The rate is the slider." and the slider rate is in effect.
**Why it matters**: The plan says "The line and the two buttons read this one state so the disabled button and the reason never disagree". The current provider guards `milliseconds.is_finite()` in `preview.rs:4612-4615`, so the mismatch is unreachable today. A future producer or a test fixture can reach it. Use one predicate in both functions.

### N2, The browser case's range-key comment is false for arrows

**Where**: `examples/folder-viewer/tests/browser/playback-timing.mjs:262-263`.
**What**: The comment says "The range input owns Arrow and Home. Their native value change reaches the same input handler as a pointer drag." The page key handler at `page.html:17026-17031` calls `event.preventDefault()` for ArrowRight and ArrowLeft and then `showIndex` or `remoteStepFrame`. The ArrowRight case passes through the global handler, not the input handler. ArrowLeft on `#fps` wrapped the image from 0 to 11 and left the rate at 10. AC6's "A focused range input keeps its own keys" is therefore false for `#fps`, and the browser case only proves that Space does not fire.
**Why it matters**: The test comment claims a mechanism the test does not establish, and AC6's sentence overstates the existing range-key rule. Correct the comment and either accept the pre-existing arrow behavior in the AC or add a case that distinguishes the two paths.

### N3, The plan's `syncTimingControls` signature is not the implementation shape

**Where**: `.claude/plans/F-332-design.md:69` and `examples/folder-viewer/src/page.html:17261-17299`.
**What**: The plan says `syncTimingControls()` "computes whether file timing is offered, sets the two buttons, disables `#fps` when File timing is active, and writes the existing sentence". The implementation writes the sentence in `syncCineLine` and gives `syncTimingControls` only the control state.
**Why it matters**: The behavior is equivalent and the split is cleaner for the `cineShown` cache. The plan and the implementation should agree on the documented signature, or the plan should record the split as a routine choice.

## Verified clean

- Markup. File timing and Custom FPS sit in `#ribbon-panel-playback` beside `#fps`. `#use-slider` is removed. `#cine-line`, `#scrub` and `#counter` remain in the `.scrubber` row for Image and Compare.
- Control state. Exactly one of the two buttons carries `aria-pressed="true"`. File timing is disabled when not offered. `#fps` is disabled when File timing is offered and preferred, enabled in Custom FPS and enabled when File timing is not offered.
- Timing selection. `fileInterval` returns null in Custom FPS, null across files and null across streams. `stepInterval` falls back to `1000 / (Number(fpsInput.value) || 10)`. Same-file Frame Time and same-stream video interval are preserved.
- Sentences. Frame Time, video interval, vector, rate-only, unusable, unreadable and no-Frame-Time cases keep the existing sentences. The line and the disabled state agree for every provider-reachable input.
- Preference. `cineFps` keeps its document field, the legacy `ocelli.fps` key, the 1 to 30 validation and the 10 fallback. Reload returns the mode to File timing.
- Playback and position. The mode switch during cine keeps `playToken` and does not jump the index. The Compare switch does not start cine or move the image. Pointer and keyboard scrubbing and the counter work.
- Space. Space toggles cine from Image and Compare, and it does not fire while `#fps` holds focus.
- Docs. `README.md`, `use.html`, `more.html`, `feature-availability.md` and `series-open.md` match the tree for the reachable local-stack and video behavior.
- Rust source assertion. `play_uses_the_file_frame_time` passes and checks the new `fileTimingOffered` and `syncTimingControls` fragments.
- Boundary. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.
- Mutation. The `fileInterval` custom-mode mutation went red. The prior `fpsInput.disabled` mutation receipt went red. The `preview.rs` source assertion is present and fails on the old strings.

## Limitations and handoff

- D1 is source-inspected, not browser-reproduced. No waveform or remote-frame fixture was run in this pass.
- `preferences.mjs`, `marks-history.mjs` and the full `gate viewer-browser` were not run. The unchanged `#fps` consumers were read, not executed. The gate registration gap is recorded as D2.
- AC8 remains external. The equipped Chrome 159.0.8154.112 and Quadro P400 receipt is not claimed. The focused browser run used the pinned Playwright Chromium, not the approved stable identity.
- The Rust test's pipeline exit was unverified because the shell reported an empty `pipestatus` value. The test's own output line says `1 passed; 0 failed`.
- This pass is a bounded review, not completed acceptance or sprint readiness. The next owner remediates D1 and D3, registers D2, and requests a fresh independent pass over the changed material. The reviewer did not stage, commit or change source.
