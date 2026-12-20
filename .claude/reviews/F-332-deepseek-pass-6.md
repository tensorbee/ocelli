# F-332 review, pass 6

**Reviewed**: staged tree `da0dd4eb39cd0b739f61d0e5f8b6dab8ced4188b` (19 files, 1749 insertions, 53 deletions). The delta from `d316fe0c17730ba8c4882b81a6850d5db740ccc3` is `examples/folder-viewer/src/page-playback.test.ts` (+32), `examples/folder-viewer/src/page.html` (+9/-?), `examples/folder-viewer/tests/browser/playback-timing.mjs` (+211/-?), `examples/folder-viewer/tests/browser/preferences.mjs` (+156/-?), `examples/folder-viewer/tests/preview.rs` (+2) and the staged pass-5 review report. The review report is ignored as a diff. The docs and plan are unchanged from `d316fe0c`. No unstaged source paths were reviewed.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 0 defects, 0 smells, 1 nitpick.

## Acceptance challenged

The delta closes the pass-5 D1 focused-key finding and the pass-5 D2 browser and gated coverage finding. Pass-5 D1 is closed by `timingButtonTarget(event)` and the `onKey` guard `if (timingButtonTarget(event)) return;`. The unit cases run the actual `onKey` for the two timing buttons and assert neither `preventDefault` nor `togglePlay` is called, while a non-button target still uses Space for cine. The Rust AC10 fragment also asserts the guard and the function. The mutation that removes the guard fails one unit case, and the restored copy passes 25 `page-playback` cases.

Pass-5 D2 is closed by the real pointer and keyboard checks in `playback-timing.mjs` and the same checks inside the gated `preferences/default` entry. The browser case now clicks the visible scrubber under Image and Compare, checks the accepted painted image, SOP Instance UID, frame and counter at each step, runs ArrowLeft, ArrowRight, Home and End under both tabs, focuses the timing buttons and sends Space and Enter, switches mode while cine runs and asserts the play token, and sends Space and ArrowLeft on the focused rate slider. `preferences.mjs` mirrors the checks and `timingProblems` fails the gated entry on a mismatch.

The `videoInterval` comment now names Custom FPS instead of the removed Use the slider control. The comment fix is correct.

AC1, AC2, AC3, AC4, AC5, AC6, AC7 and AC9 remain covered. AC8 is external and is planned after the review reports are staged, so its missing equipped receipt is not counted as a defect. The equipped Chrome path is present.

The plan's AC6 says Space toggles cine and a focused range input keeps its own keys. The timing buttons are buttons, not range inputs. The guard keeps their native Space and Enter and suppresses the global Space handler, which matches the plan's wrong-implementation rejection of "A global Space handler that fires while a control is focused". The guard also suppresses every other global shortcut on the timing buttons, which is the pass-6 nitpick.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test -- page-playback page-video` | staged `page.html`, `page-playback.test.ts`, `page-video.test.ts` | Executed now | 2 files passed, 104 tests passed, exit 0. |
| `bin/ocelli.sh cargo test -p ocelli-folder-viewer --test preview play_uses_the_file_frame_time` | staged `preview.rs` and `page.html` | Executed now | `play_uses_the_file_frame_time ... ok`, 1 passed, 0 failed, exit 0. |
| Mutation, remove `if (timingButtonTarget(event)) return;` | isolated `/tmp/opencode/f332-pass6-mutation` copy | Executed now | 1 failed, 24 passed, exit 1. Restored copy, 25 passed, exit 0. The focused-key case now guards the order. |
| Gate and recipe registration | `bin/ocelli.sh:73`, `bin/ocelli.sh:322`, `workflow-recipes.json:345` | Read now | `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. `playback-timing.mjs` is not in the named workflow inventory. |
| Gated `observeTiming` and `timingProblems` | staged `preferences.mjs` | Read now | The gated entry runs the pointer, keyboard, timing-button and rate-slider checks and pushes a problem on a mismatch. It covers the waveform and remote refusals. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` lines 190-192 | Prior receipt | Chrome 159.0.8154.112 printed `playback timing: OK`, and the gated preferences run passed. Not re-run this pass under the no-browser instruction. |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, The timing-button guard suppresses every global shortcut, not only Space and Enter

**Where**: `examples/folder-viewer/src/page.html:16942` and `:17112-17114`.
**What**: `onKey` returns for the two timing buttons before the Escape branch, the modal and typing guards, the undo chord, the arrow branches, Delete and Backspace, the zoom keys and the Space branch. The unit case and the browser case cover Space and Enter only. A user who focuses a timing button and presses ArrowLeft, Delete or the undo chord gets no global action, where the previous code would have stepped the image, deleted a selected mark or undone it.
**Why it matters**: The plan's AC6 names Space and a focused range input. The plan also says to preserve the existing pointer and keyboard scrubbing paths. The timing buttons are buttons, so suppressing the global Space handler is defensible as "a focused control keeps its own keys". Suppressing the arrow stepping, Delete and the undo chord is broader than the plan's sentence and is not exercised. The guard could be narrowed to Space and Enter, or the plan and the cases could state the full "a focused timing button keeps its keys" policy. This is a nitpick, not a defect, because the timing buttons are controls and the plan's wrong-implementation rejection already rejects a global Space handler on a focused control.

## Verified clean

- Pass-5 D1 is closed. `timingButtonTarget` identifies the two timing buttons. `onKey` returns before the global shortcuts for them. The actual `onKey` unit cases assert no `preventDefault` and no `togglePlay` for Space on either timing button, and Space on a non-button target still calls both. The mutation removing the guard fails one case, and the restored copy passes 25 cases.
- Pass-5 D2 is closed. `playback-timing.mjs` uses real Playwright pointer clicks on the visible scrubber under Image and Compare, with the painted image, SOP Instance UID, frame and counter checked at each step. ArrowLeft, ArrowRight, Home and End run under both tabs. The timing buttons are focused and Space and Enter are sent, including a switch while cine runs, with the play token and mode asserted. The rate slider is focused and Space is sent before ArrowLeft.
- `preferences.mjs` runs the same pointer, keyboard, timing-button and focused rate Space checks inside the gated `preferences/default` entry. `timingProblems` fails the entry on a mismatch, including the Image and Compare painted states, the timing-button Space and Enter, the playing switch, the rate slider and the waveform and remote refusals.
- The `videoInterval` comment now names Custom FPS. The comment is correct.
- The pass-1 to pass-4 findings remain closed. The waveform and remote refusals, the empty and loading sentences, the cross-file mode preservation, the finite-timing predicate, the `#fps` keyboard ownership, the plan signature split and the File handler order remain covered.
- The docs and plan are unchanged from `d316fe0c`. The `README.md`, `use.html`, `more.html`, `feature-availability.md` and `series-open.md` claims remain accurate for the reachable states.
- The boundary is unchanged. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.
- The isolated copy was restored after the mutation. The restored copy passes 25 `page-playback` cases.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and is planned after the review reports are staged.
- The `preferences.mjs` `timingProblems` does not check `fileDisabled === false` after the cross-file step or `customPressed` and `fpsDisabled` on the waveform and remote before the click. The `syncTimingControls` unit cases cover the control state. This is a test-completeness note, not a defect.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. AC8 is separate.
- The pass-6 nitpick is the breadth of the timing-button guard. It does not block. If the plan's "Preserve ... the existing pointer and keyboard scrubbing paths" is meant to include the arrow keys with a timing button focused, the guard should be narrowed or a case added for the other global keys.
- This pass is a bounded clean review, not completed acceptance or sprint readiness. Codex records the review.
