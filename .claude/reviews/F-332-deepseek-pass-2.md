# F-332 review, pass 2

**Reviewed**: staged tree `7bba240f4667832c133ccb0fd95274ccf786ab24` (14 files, 960 insertions, 50 deletions). The plan is now staged. The untracked pass-1 review file is not reviewed as tree content. No unstaged source paths were reviewed.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 1 defect, 0 smells, 2 nitpicks.

## Acceptance challenged

AC1, AC2, AC3, AC4, AC5, AC6, AC7 and AC9 were challenged against the page functions, the unit cases and the gated `preferences.mjs` entry. AC8 is external and is in progress separately, so its missing equipped receipt is not counted as a defect. The implementation of the equipped Chrome path is present in `playback-timing.mjs`.

Pass-1 findings D1, D2, D3, N1, N2 and N3 are closed. The pass-1 phrase "File timing is visible, active and disabled on the synthetic CT" was imprecise and is clarified here. The tree and the pass-2 `timingProblems` fallback check show File timing visible and disabled with `aria-pressed="false"`, Custom FPS active with `aria-pressed="true"`, and `#fps` enabled. File timing is not active on that stack.

The new adjacent case is an empty local viewport before a series loads. Clicking Custom FPS there sets the preferred mode custom, disables File timing and leaves `#cine-line` empty. The plan says a disabled File timing button always has a sentence that names the reason, so this is the pass-2 defect.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test -- page-playback page-video` | staged `page.html`, `page-playback.test.ts`, `page-video.test.ts` | Executed now | 2 files passed, 97 tests passed, exit 0. |
| `bin/ocelli.sh cargo test -p ocelli-folder-viewer --test preview play_uses_the_file_frame_time` | staged `preview.rs` and `page.html` | Executed now | `play_uses_the_file_frame_time ... ok`, 1 passed, 0 failed, exit 0. |
| Mutation, `stepInterval` sets `timingMode = "custom"` before the saved-rate return | isolated `/tmp/opencode/f332-pass2-mutation` copy | Executed now | 2 failed, 16 passed, exit 1. Restored copy, 18 passed, exit 0. D3 is closed. |
| Gate and recipe registration | `bin/ocelli.sh:73`, `bin/ocelli.sh:322`, `workflow-recipes.json:345` | Read now | `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. `playback-timing.mjs` is not in the named workflow inventory, as the progress note says. |
| Gated `observeTiming` and `timingProblems` | staged `preferences.mjs` | Read now | The gated entry runs the local, waveform and remote assertions and pushes problems that fail the script. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` lines 109-119 | Prior receipt | Chrome 159.0.8154.112 printed, `playback timing: OK`, and the gated preferences run printed the F-332 line. Not re-run this pass under the no-browser instruction. |
| Finite-timing and rate-key mutations | Prior receipt, `F-332-progress.md` lines 81-86 | Prior receipt | The finite-predicate mutation and the `node.id === "fps"` removal went red. Not re-run this pass. |
| Empty local viewport path | Source inspection, `page.html` `cineText` no-info return, `timingRefusalText` empty return, `syncCineLine` state and the Custom handler | Executed by source | After clicking Custom FPS before a series loads, `timingState(null, next)` gives `{offered:false, text:""}`, File timing is disabled, Custom FPS is active and `#cine-line` is empty. Not browser-exercised. |

## Defects

### D1, An empty local viewport disables File timing with no reason

**Where**: `examples/folder-viewer/src/page.html:17240-17270` (`cineText` no-info return), `17280-17300` (`timingRefusalText`, `timingState`, `syncCineLine`), `5719-5729` (the Custom FPS handler).
**What**: Before a series loads the viewport has no image. Clicking `#timing-custom` sets `timingMode = "custom"` and calls `syncCineLine()`. `timingRefusalText(vp)` returns `""` for a local empty viewport, `timingState(null, next)` returns `{offered:false, text:""}`, and `syncTimingControls` disables File timing and activates Custom FPS. `#cine-line` is empty, so the disabled File timing button has no reason sentence.
**Why it is wrong**: The approved plan's invariant says "A disabled File timing button always has a sentence that names the reason". The refusal policy says "File timing is visible and disabled when not offered. The existing sentence names why the rate is the slider". The waveform and remote-frame refusals are now covered, but the no-image local viewport is not. The page is reachable before any series loads, so this is not a theoretical branch.
**Evidence**: Source path as above. `cineText` returns `""` when `info` is null. `timingRefusalText` returns `""` for a local viewport. `syncCineLine` takes the `timingState` branch, and `syncTimingControls({offered:false,text:""})` disables File and activates Custom. Not browser-exercised. The browser cases cover a Frame Time stack, the synthetic CT, the waveform and the remote frame, but not an empty local viewport.
**Scope and regression**: The Playback ribbon is available before a series loads. Clicking Custom FPS then leaves a disabled File button with no reason, and the preferred mode is custom. Affected consumers are the Playback ribbon and the `#cine-line` sentence. Smallest meaningful regression: give the no-image local viewport its own sentence, or hide the timing group until an image is displayed, and add a browser case that clicks Custom FPS before loading a series.

## Smells

None.

## Nitpicks

### N1, The scrubber's Home key comment is false

**Where**: `examples/folder-viewer/src/page.html:17119-17127` (`typingTarget` comment), `examples/folder-viewer/tests/browser/playback-timing.mjs:249-251` (comment).
**What**: The comments say the scrubber's Arrow and Home step the image through the shortcut handler. The page key handler has ArrowLeft, ArrowRight, ArrowUp and ArrowDown but no Home branch, so Home changes the range natively and fires the input handler. ArrowRight is intercepted by the shortcut handler. The browser test's Home assertion passes through the native input, not the shortcut handler.
**Why it matters**: The observable outcome is correct, but the mechanism claim is false and the test comment overstates it. Correct the comment to say ArrowRight uses the shortcut handler and Home uses the range's native key.

### N2, The File timing handler short-circuits its own refusal

**Where**: `examples/folder-viewer/src/page.html:5719-5722`.
**What**: `if (timingFileButton.disabled || timingRefused()) return;` checks `disabled` first. On a waveform or remote frame the File button is disabled, so a forced click returns before `timingRefused()` and does not write the status refusal. The line already carries the refusal from `syncCineLine`.
**Why it matters**: The plan's step 5 says a click on either button on a waveform or remote frame writes the existing refusal sentence. The Custom button writes it. The File button does not. A normal click cannot reach the disabled File button, so this is not blocking. Reorder the checks or document that the line is the refusal for the File button.

## Verified clean

- Pass-1 D1 is closed. `timingRefusalText` and `timingRefused` write the waveform and remote refusals. Both handlers guard. `syncCineLine` uses the refusal as the state. `drawSignal` and `showRemoteFrame` call `syncCineLine` for the active viewport. The browser evidence is a prior receipt.
- Pass-1 D2 is closed. `preferences.mjs` is extended, `bin/ocelli.sh` runs it in `viewer-browser`, and the `preferences/default` recipe runs `observeTiming` and `timingProblems`. The focused `playback-timing.mjs` is not in the named inventory, but the gated entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt, which is an evidence-identity limitation, not a missing implementation.
- Pass-1 D3 is closed. The cross-file and invalid-timing unit cases assert `timingMode`. The mutation sets `timingMode = "custom"` in `stepInterval` and goes red on both cases. The restored suite is green.
- Pass-1 N1 is closed. `fileTimingOffered` and `cineText` share `Number.isFinite(ms) && ms > 0`. The non-finite `1e999` case is not offered and says no Frame Time.
- Pass-1 N2 is closed. `typingTarget` returns true for `#fps` and false for `#scrub`. The browser case asserts ArrowLeft changes the rate and not the image.
- Pass-1 N3 is closed. The plan documents `timingState(image, next)` and `syncTimingControls(state)`.
- Markup, control state, timing selection, sentences, preference, playback position, Space, docs, boundary and the Rust source assertion are clean as in pass 1, with the added refusal and keyboard coverage.
- The pass-1 stale phrase is clarified. On the synthetic CT File timing is visible and disabled with `aria-pressed="false"`, Custom FPS is active with `aria-pressed="true"`, and `#fps` is enabled. The `timingProblems` fallback check asserts those values.
- The new `syncCineLine` calls are on waveform draw and remote frame display, not the per-frame render loop. The `cineShown` cache still suppresses repeated DOM writes.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and in progress.
- The empty-viewport defect is source-inspected, not browser-exercised. Add a browser case that clicks Custom FPS before loading a series.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt.
- The `preferences.mjs` `timingProblems` does not check `fileDisabled === false` after the cross-file step or `customPressed` and `fpsDisabled` on the waveform and remote before the click. The `syncTimingControls` unit cases cover the control state, so this is a test-completeness note, not a defect.
- This pass is a bounded review, not completed acceptance or sprint readiness. The next owner fixes the empty-viewport sentence, reorders or documents the File handler, corrects the Home comment, and requests a fresh independent pass. Codex records.
