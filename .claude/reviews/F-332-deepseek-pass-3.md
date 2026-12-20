# F-332 review, pass 3

**Reviewed**: staged tree `f48e1e793936d86acd0a424b36b9a3a688174001` (16 files, 1168 insertions, 51 deletions). The pass-2 repair against `7bba240f4667832c133ccb0fd95274ccf786ab24` touches `page.html`, `page-playback.test.ts` and `playback-timing.mjs`. The two staged review reports are prior artefacts and are not reviewed as changed code. The plan and docs are unchanged from `7bba240f`. No unstaged source paths were reviewed.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 2 defects, 0 smells, 1 nitpick.

## Acceptance challenged

AC1, AC2, AC3, AC4, AC5, AC6, AC7 and AC9 were challenged against the page functions, the unit cases and the gated `preferences.mjs` entry. AC8 is external and is in progress separately, so its missing equipped receipt is not counted as a defect. The equipped Chrome path is present in `playback-timing.mjs`.

The pass-2 D1 empty-viewport repair is correct for the null-image case. `cineText(null, next)` returns "This cell shows no image. The rate is the slider.", and the new `syncCineLine` case shows File timing disabled, Custom FPS active and `#fps` enabled. The loading-image case, an image with `info: null`, is a separate branch and is not exercised by any test. A mutation to an empty string passes all 20 `page-playback` cases, so D2 records the uncovered branch.

The pass-2 N1 comment repair is correct. `typingTarget` now says ArrowRight uses the shortcut handler and Home uses the range's native key, and the `playback-timing.mjs` AC5 comment says the same.

The pass-2 N2 handler repair is correct in the page, but the focused Rust source assertion was not updated. `preview.rs:1344` still expects the old order, so `play_uses_the_file_frame_time` fails. D1 records the failure.

The pass-2 gate registration is unchanged. `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs `observeTiming`. The focused `playback-timing.mjs` is not in the named workflow inventory, as the progress note says. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. AC8 is scheduled separately.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test -- page-playback page-video` | staged `page.html`, `page-playback.test.ts`, `page-video.test.ts` | Executed now | 2 files passed, 99 tests passed, exit 0. |
| `bin/ocelli.sh cargo test -p ocelli-folder-viewer --test preview play_uses_the_file_frame_time` | staged `preview.rs` and `page.html` | Executed now | FAILED, exit 101. Error: `AC10: the page lacks if (timingFileButton.disabled || timingRefused()) return;`. |
| Mutation, the loading-image no-info sentence changed to `""` | isolated `/tmp/opencode/f332-pass3-mutation` copy | Executed now | 20 passed, exit 0. The no-info branch is unguarded. |
| Mutation, the File handler order reverted to `disabled` first | isolated copy | Executed now | 20 passed, exit 0. The unit tests do not catch the order. The Rust source assertion still expects the old order and fails on the new one. |
| Restored isolated copy | isolated copy | Executed now | 20 passed, exit 0. |
| Gate and recipe registration | `bin/ocelli.sh:73`, `bin/ocelli.sh:322`, `workflow-recipes.json:345` | Read now | `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. `playback-timing.mjs` is not in the named inventory. |
| Gated `observeTiming` and `timingProblems` | staged `preferences.mjs` | Read now | The gated entry runs the local, waveform and remote assertions and fails the script on a problem. It does not exercise an empty local viewport. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` lines 109-119 | Prior receipt | Chrome 159.0.8154.112 printed, `playback timing: OK`, and the gated preferences run printed the F-332 line. Not re-run this pass under the no-browser instruction. |

## Defects

### D1, The Rust source assertion for the File handler order is stale and fails

**Where**: `examples/folder-viewer/tests/preview.rs:1344`, `examples/folder-viewer/src/page.html:5721`.
**What**: The pass-2 repair changed the File timing handler to `if (timingRefused() || timingFileButton.disabled) return;`. The source assertion in `preview.rs:1344` still requires `if (timingFileButton.disabled || timingRefused()) return;`, so `play_uses_the_file_frame_time` fails with `AC10: the page lacks if (timingFileButton.disabled || timingRefused()) return;`.
**Why it is wrong**: The focused feature check is part of the plan's verification set. The tree cannot pass its own source assertion while the handler order and the assertion disagree. The pass-2 N2 repair is correct in the page, but the assertion was not updated.
**Evidence**: `bin/ocelli.sh cargo test -p ocelli-folder-viewer --test preview play_uses_the_file_frame_time` exits 101 and prints the AC10 error. The fragment at `preview.rs:1344` is the old order. The page at `page.html:5721` is the new order.
**Scope and regression**: The `play_uses_the_file_frame_time` source assertion and the feature verification. The unit suite passes, so the failure is isolated to the Rust source assertion. Smallest meaningful regression: update `preview.rs:1344` to the new order and re-run the focused Rust test. The `syncTimingControls` assertion in the same test still passes.

### D2, The loading-image no-info sentence is not exercised by any test

**Where**: `examples/folder-viewer/src/page.html:17247-17248` (`cineText` null-image and no-info returns), `examples/folder-viewer/src/page-playback.test.ts:109-176`.
**What**: The pass-2 repair added `if (!info) return "This image gives no timing. The rate is the slider.";`. The new tests cover `timingState(null, null)` and `syncCineLine` with `displayedImage: () => null`, which take the `if (!image)` branch. No test constructs an image with `info: null`, so the no-info branch is never executed. A mutation changing that return to `""` passes all 20 `page-playback` cases.
**Why it is wrong**: The plan says "A disabled File timing button always has a sentence that names the reason". The loading-image transition is exactly the state where an image has no timing information yet. The branch is present, looks authoritative and is never reached by a test, which is the defect class that survives a green suite. The mutation to `""` proves the branch is unguarded.
**Evidence**: Isolated-copy mutation of the no-info return to `""`, 20 passed, exit 0. Restored copy, 20 passed. The `timingState` tests use `frameImage` with `info` present and `timingState(null, null)` for the null image. The `syncCineLine` test uses `displayedImage: () => null`. No case uses `{ file, frame, info: null }`.
**Scope and regression**: The loading-image sentence and the disabled File timing reason. Affected consumers are the `#cine-line` sentence and the two timing buttons during a loading image. Smallest meaningful regression: add a `timingState({ file, frame, info: null }, next)` case that expects the no-info sentence and `offered: false`, and a `syncCineLine` case with an image whose `info` is null that expects the same sentence with File timing disabled and Custom FPS effective.

## Smells

None.

## Nitpicks

### N1, The progress note's pass-2 section is stale

**Where**: `.claude/scratch/F-332-progress.md:131-135`.
**What**: The pass-2 section says the patch is "not applied and nothing is staged", but the staged tree `f48e1e793936d86acd0a424b36b9a3a688174001` contains the `page.html`, `page-playback.test.ts` and `playback-timing.mjs` changes. The handoff record does not describe the tree the reviewer is looking at.
**Why it matters**: The next owner reads the progress note to resume. A stale "not applied" claim can send them to reapply a patch that is already staged. Update the pass-2 section to record that the patch is applied and staged, and keep the temp-copy evidence separate.

## Verified clean

- The null-image empty-viewport repair is correct. `cineText(null, next)` returns "This cell shows no image. The rate is the slider." The new `syncCineLine` case asserts File timing disabled, `aria-pressed="false"`, Custom FPS active with `aria-pressed="true"`, and `#fps` enabled.
- The no-info sentence is present. It is not tested, which is D2.
- The `typingTarget` comment now correctly says ArrowRight uses the shortcut handler and Home uses the range's native key. The `playback-timing.mjs` AC5 comment matches.
- The File timing handler checks `timingRefused()` before `disabled`. The code is correct. The `preview.rs` source assertion is stale, which is D1.
- The pass-1 D1, D2, D3, N1, N2 and N3 remain closed from pass 2. The pass-2 D1 is fixed for the null image. The pass-2 N1 comments are fixed. The pass-2 N2 handler order is fixed in the page.
- The unit suite passes 99 tests. The isolated-copy mutations and the restored copy pass 20 `page-playback` cases.
- The docs and plan are unchanged from `7bba240f`. The new empty and loading sentences are consistent with the plan's "disabled File timing always has a reason" invariant. The `README.md`, `use.html`, `more.html`, `feature-availability.md` and `series-open.md` claims remain accurate for the reachable states.
- The boundary is unchanged. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and scheduled after the reports are staged.
- The empty-viewport sentence is unit-tested, not browser-tested. The gated `preferences/default` entry starts from a loaded folder and does not exercise an empty local viewport. The separate AC8 gate can add that case if the operator wants browser evidence for the transition.
- The File handler order is covered by the `preview.rs` source assertion once it is updated. The unit tests do not catch a revert, and the browser cases click only Custom FPS on the waveform and remote frame. Add a File-click case if the plan's "either button" sentence needs behavioural coverage.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt.
- The pass is bounded. The next owner updates `preview.rs:1344`, adds the loading-image unit cases, refreshes the progress note, and requests a fresh independent pass. Codex records.
