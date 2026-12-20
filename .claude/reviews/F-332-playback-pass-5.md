# F-332 review, pass 5

**Reviewed**: staged tree `d316fe0c17730ba8c4882b81a6850d5db740ccc3` on `d1aaca78`, including the four prior reports.
**Author / reviewer**: DeepSeek via OpenCode implemented the feature. Codex reviewed after the clean fourth DeepSeek pass. Codex approved the design.
**Result**: 2 defects, 0 smells, 1 nitpick.

## Acceptance challenged

I tested the focused timing buttons in combination with the global cine shortcut, then scrubbed the real two-file MR fixture under Image and Compare in Chrome Stable 159.0.8154.112. I inspected the timing fallback, unsupported routes, preferences and the test changes.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `node_modules/.bin/vitest run page-playback.test.ts` | Isolated copies of the staged page and test | Now | 0, 23 passed. Invert the custom mode check in fileInterval and 3 fail with exit 1 for same-file, custom and video. Restore the page and all 23 pass again |
| `node check.mjs` | Temporary variant of playback-timing.mjs with the release viewer, the same synthetic timing folder and actual keyboard and pointer input | Now | 0, observer printed preferred file mode and playing true after Space on Custom FPS. Image click at 75 percent painted image 6 of 8. Compare at 25 percent painted 3 of 8. End reached 8 in both |
| Focused and gated entry checks | F-332 progress note and DeepSeek reports | Prior | Separate from full viewer-browser verification, which remains open |

## Defects

### D1, Space on a timing button starts cine

**Where**: examples/folder-viewer/src/page.html, timing button listeners near 5720 and global key handling near 17037.
**What**: With a timed image paused, focus Custom FPS and press Space. Play starts and the preference remains file. The document prevents native button activation.
**Why it is wrong**: AC1 and AC6 require usable timing choices and preservation of the current position. A focused button must be operable without triggering a different action.
**Evidence**: Chrome observed `file, true, timing-custom` on the staged tree.
**Scope and regression**: Keep Space for cine outside the timing buttons. Test Space and Enter on each button, including a switch while playing, and assert preferred mode, play token and no unintended step.

### D2, The browser case does not perform its claimed pointer check

**Where**: examples/folder-viewer/tests/browser/playback-timing.mjs, lines 225 to 273.
**What**: The AC5 case writes value and dispatches input while Playback is selected. It skips pointer hit testing, the Image and Compare tab combinations and End. The assertion about Space on the focused FPS slider follows ArrowLeft.
**Why it is wrong**: The S55 allocation explicitly requires pointer and keyboard scrubbing from both Image and Compare. A hidden or obstructed control could still pass.
**Evidence**: The independent probe above exercised both tabs successfully, so the missing coverage is in the test.
**Scope and regression**: Use actual Playwright pointer input on the visible range under each tab and verify the accepted painted image and counter. Exercise Home, End and arrows there. Prove the rate slider retains focus before sending Space. Keep the regular gated path covered.

## Smells

None.

## Nitpicks

The comment at page.html lines 17200 to 17201 still names the removed Use the slider control. Update it to Custom FPS.

## Verified clean

The observed click and End results agree with the counter in both tabs. The timing tests detect reversal of the mode predicate.

## Limitations and handoff

DeepSeek owns the two fixes, a new peer review and the equipped run. I did not independently exercise remote playback or the video decoder in this pass. The prior reports describe their respective trees.
