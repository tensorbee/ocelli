# F-332 review, pass 4

**Reviewed**: staged tree `077e1a37786362baaec7d0e4765d8817c62b1d40` (17 files, 1298 insertions, 51 deletions). The delta from `f48e1e793936d86acd0a424b36b9a3a688174001` is `examples/folder-viewer/tests/preview.rs` (one fragment) and `examples/folder-viewer/src/page-playback.test.ts` (51 lines). `page.html` and `playback-timing.mjs` are unchanged from `f48e1e79`. The staged pass-3 review report is ignored as a diff. `.claude/scratch/F-332-progress.md` is local and was read as context. No unstaged source paths were reviewed.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

The delta closes pass-3 D1, pass-3 D2 and the pass-3 handler-order gap. Pass-3 D1 was the stale `preview.rs` AC10 fragment. The fragment now expects `if (timingRefused() || timingFileButton.disabled) return;`, and `play_uses_the_file_frame_time` passes. Pass-3 D2 was the untested loading-image sentence. The new `timingState` and `syncCineLine` cases construct an image with `info: null`, and a mutation to an empty no-info return fails both. The handler-order gap was the untested File timing click handler. The new case extracts the actual handler body from `page.html`, runs it with `timingRefused()` true and the button disabled, and asserts the refusal runs once, `syncCineLine` does not run and the mode stays Custom. Reverting the order fails that case.

AC1, AC2, AC3, AC4, AC5, AC6, AC7 and AC9 are unchanged from pass 3. AC8 is external and is planned after the review reports are staged, so its missing equipped receipt is not counted as a defect. The equipped Chrome path is present in `playback-timing.mjs`.

The empty local viewport and the loading image are now unit-tested. They are not browser-tested. The gated `preferences/default` entry starts from a loaded folder and does not exercise either transition. The separate AC8 gate can add those cases.

The progress note's pass-2 section now records that the patch was applied with `git apply --index` and is staged in `f48e1e7`. The pass-3 section records the fragment update, the loading cases, the handler-order case, the mutations, the 102-test run and the passing Rust test. The stale "not applied" claim from pass 3 is fixed.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test -- page-playback page-video` | staged `page.html`, `page-playback.test.ts`, `page-video.test.ts` | Executed now | 2 files passed, 102 tests passed, exit 0. |
| `bin/ocelli.sh cargo test -p ocelli-folder-viewer --test preview play_uses_the_file_frame_time` | staged `preview.rs` and `page.html` | Executed now | `play_uses_the_file_frame_time ... ok`, 1 passed, 0 failed, exit 0. |
| Mutation, the loading-image no-info sentence changed to `""` | isolated `/tmp/opencode/f332-pass4-mutation` copy | Executed now | 2 failed, 21 passed, exit 1. Restored copy, 23 passed, exit 0. The loading cases now guard the branch. |
| Mutation, the File handler order reverted to `disabled` first | isolated copy | Executed now | 1 failed, 22 passed, exit 1. Restored copy, 23 passed, exit 0. The handler-order case now guards the order. |
| Gate and recipe registration | `bin/ocelli.sh:73`, `bin/ocelli.sh:322`, `workflow-recipes.json:345` | Read now | `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. `playback-timing.mjs` is not in the named workflow inventory. |
| Gated `observeTiming` and `timingProblems` | staged `preferences.mjs` | Read now | The gated entry runs the local, waveform and remote assertions and fails the script on a problem. It does not exercise an empty local viewport or a loading image. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` lines 109-119 | Prior receipt | Chrome 159.0.8154.112 printed, `playback timing: OK`, and the gated preferences run printed the F-332 line. Not re-run this pass under the no-browser instruction. |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- Pass-3 D1 is closed. `preview.rs:1344` expects the new order, and the focused Rust test passes. The same test still asserts the `timingRefusalText` fragments, the `syncTimingControls` `fpsInput.disabled = !custom` fragment and the Custom handler guard.
- Pass-3 D2 is closed. `timingState` on `{ file, frame, info: null }` returns `offered: false` and "This image gives no timing. The rate is the slider." The `syncCineLine` loading case shows File timing disabled with `aria-pressed="false"`, Custom FPS active with `aria-pressed="true"` and `#fps` enabled. The no-info mutation fails both cases.
- The handler-order gap is closed. The new case extracts the actual `timingFileButton` click handler from `page.html`, runs it with the refusal true and the button disabled, and asserts the refusal runs once, `syncCineLine` does not run and the preferred mode stays Custom. The reverted-order mutation fails that case.
- The empty local viewport case from pass 2 remains green. `cineText(null, next)` returns "This cell shows no image. The rate is the slider." The `syncCineLine` empty-viewport case shows File timing disabled, Custom FPS active and `#fps` enabled.
- The pass-1 and pass-2 findings remain closed. The waveform and remote refusals, the cross-file mode preservation, the finite-timing predicate, the `#fps` keyboard ownership and the plan signature split are unchanged and still covered.
- The docs and plan are unchanged from `f48e1e79`. The empty and loading sentences are consistent with the plan's "disabled File timing always has a reason" invariant. `README.md`, `use.html`, `more.html`, `feature-availability.md` and `series-open.md` remain accurate for the reachable states.
- The boundary is unchanged. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.
- The isolated copy was restored after each mutation. The restored copy passes 23 `page-playback` cases.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and is planned after the review reports are staged.
- The empty-viewport and loading-image states are unit-tested, not browser-tested. The gated `preferences/default` entry starts from a loaded folder. The separate AC8 gate can add those transitions if the operator wants browser evidence for them.
- The `preferences.mjs` `timingProblems` does not check `fileDisabled === false` after the cross-file step or `customPressed` and `fpsDisabled` on the waveform and remote before the click. The `syncTimingControls` unit cases cover the control state. This is a test-completeness note, not a defect.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. AC8 is separate.
- This pass is a bounded clean review, not completed acceptance or sprint readiness. Codex records the review.
