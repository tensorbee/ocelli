# F-332 review, pass 8

**Reviewed**: staged tree `8ebc5e15838063802a530bb3c2cb4dcd700cebe1` (19 staged paths). The delta from `44d3bb51b16c2ecacb54bae9df43947a1733c0c0` is nine files, 107 insertions and 17 deletions: `examples/folder-viewer/src/page.html`, `examples/folder-viewer/src/page-playback.test.ts`, `examples/folder-viewer/src/page-remote.test.ts`, `examples/folder-viewer/src/page-volume.test.ts`, `examples/folder-viewer/src/page-waveform.test.ts`, `examples/folder-viewer/tests/browser/playback-timing.mjs`, `examples/folder-viewer/tests/browser/preferences.mjs`, `examples/folder-viewer/tests/preview.rs` and the staged pass-7 review report. The review report is ignored as a diff. The plan, `README.md` and the docs are unchanged from `44d3bb51`. No unstaged source path was reviewed.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. Independence is per changed material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 1 defect, 0 smells, 2 nitpicks.

## Acceptance challenged

Pass-7 closes the pass-6 nitpick. `timingButtonTarget` now returns true only for Space or Enter on the two timing buttons, so ArrowRight on a focused timing button reaches the global navigation branch. The unit case asserts `showIndex({ viewIndex: 0 }, 1)` and one `preventDefault`, the focused browser case presses Space then ArrowRight and asserts the step, mode `custom` and no cine, and the gated `preferences/default` entry mirrors it through `focusedBefore` and `focusedStep` with a `timingProblems` check. The mutation that broadens the predicate fails one of 26 cases, and the restored copy passes 26.

The `preview.rs` AC10 fragment is updated to the narrowed body, so the pinned source fragment stays in sync with `page.html`. The test doubles in `page-remote.test.ts`, `page-waveform.test.ts` and `page-volume.test.ts` now install `timingButtonTarget` with the two button nodes and a `syncCineLine` spy, and the full `npm test` run passes 99 files and 2706 tests.

The staged tree is not green on the Rust crate. `bin/ocelli.sh test ocelli-folder-viewer` reports 195 passed and 1 failed, `the_readme_explains_viewer_preferences`. That is D1 below. AC1 to AC7 and AC9 remain covered. AC8 is external and is planned after the review reports are staged, so its missing equipped receipt is not counted as a defect.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npm test` | staged `page.html`, the staged TS suites and the rest of the workspace | Executed now | 99 files passed, 2706 tests passed, exit 0. |
| `bin/ocelli.sh test ocelli-folder-viewer` | staged `README.md`, `preview.rs`, `page.html` | Executed now | exit 101, 195 passed, 1 failed. `the_readme_explains_viewer_preferences` reports the missing "Check the **Mouse** section" line break. |
| Mutation, broaden `timingButtonTarget` to ignore `event.key` | isolated `/tmp/opencode/f332-pass8-mutation` copy | Executed now | 1 failed, 25 passed of 26, exit 1. Restored copy, 26 passed, exit 0. |
| AC10 fragment | staged `preview.rs:1348-1355` | Read now | The pinned `timingButtonTarget` body matches the staged `page.html` narrowed body. |
| Gate and recipe registration | staged `preferences.mjs`, prior pass-6 read of `bin/ocelli.sh` and `workflow-recipes.json` | Prior receipt | `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. `playback-timing.mjs` is not in the named workflow inventory. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` | Prior receipt | Chrome 159.0.8154.112 printed `playback timing: OK`, and the gated preferences run passed. Not re-run this pass under the no-browser instruction. |

## Defects

### D1, The full Rust crate test fails because the README paragraph reflow broke a pinned sentence

**Where**: `README.md:65-68` and `examples/folder-viewer/tests/preview.rs:1416-1424`.
**What**: F-332 added "The Playback ribbon's timing mode is not kept and returns to File timing on reload." to the viewer preferences paragraph. The insertion moved "section" off the "Check the **Mouse**" line, so the README now reads "Check the **Mouse**\nsection for a profile change the browser could not save." The test pins the older wrap, "Check the **Mouse** section\nfor a profile change the browser could not save.", and fails. `bin/ocelli.sh test ocelli-folder-viewer` reports 195 passed, 1 failed, exit 101.
**Why it matters**: the staged tree cannot be committed with a red crate suite, and the workflow requires the broader suite green before the review is recorded. Passes 4 and 6 ran only the focused `play_uses_the_file_frame_time`, so the regression introduced with the README edit went unseen. Repair: rewrap the paragraph so the pinned sentence keeps "Check the **Mouse** section" on one line, for example by placing the timing sentence after the Mouse sentence, or update the pinned assertion to the new wrap and keep the prose claim. Do not delete the assertion to make the crate green. Then rerun `bin/ocelli.sh test ocelli-folder-viewer`.

## Smells

None.

## Nitpicks

### N1, `timingButtonTarget` no longer describes only the target

**Where**: `examples/folder-viewer/src/page.html:17112-17115`.
**What**: the predicate now requires Space or Enter plus the two button nodes. The name says target only.
**Why it matters**: at `if (timingButtonTarget(event)) return;` a reader can read the guard as "a timing button is focused, so swallow every key", which is exactly the pass-6 behaviour that pass-7 removed. The narrowing is correct. A name such as `timingButtonActivation` or a one-line comment would remove the ambiguity. This is a nitpick, not a defect, because the call site sits next to the key branch and the unit cases pin the behaviour.

### N2, Only ArrowRight is exercised with a timing button focused

**Where**: `examples/folder-viewer/src/page-playback.test.ts:335-341`, `examples/folder-viewer/tests/browser/playback-timing.mjs:291-300`, `examples/folder-viewer/tests/browser/preferences.mjs:2301-2306`.
**What**: ArrowLeft, Home and End are exercised under Image and Compare, but not while a timing button has focus.
**Why it matters**: the predicate is key-symmetric, so ArrowLeft takes the same branch as ArrowRight, and Home and End take other branches. The risk is low. Adding ArrowLeft to the unit case would make the symmetry explicit. This is a nitpick, not a defect.

## Verified clean

- Pass-6 nitpick closed. `timingButtonTarget` requires Space or Enter plus one of the two timing buttons. Space and Enter keep native activation on both buttons. Space outside still calls `preventDefault` and `togglePlay` once. ArrowRight on a focused timing button calls `showIndex` once with the active viewport and `+1`, and does not call `togglePlay`.
- Pass-7 test doubles are correct. `page-remote.test.ts`, `page-waveform.test.ts` and `page-volume.test.ts` supply `timingFileButton`, `timingCustomButton` and a `syncCineLine` spy, and install the actual `timingButtonTarget`. The full `npm test` run passes.
- The AC10 fragment is in sync. `preview.rs:1350` pins the narrowed body, and `play_uses_the_file_frame_time` is inside the same test that passed in passes 4 and 6.
- The browser and gated coverage extend rather than replace the pass-5 checks. The focused step asserts the index, mode `custom` and `playing === false`. `preferences.mjs` returns `focusedBefore` and `focusedStep` and `timingProblems` pushes a problem on a mismatch.
- The pass-1 to pass-5 findings remain closed. The waveform and remote refusals, the empty and loading sentences, the cross-file mode preservation, the finite-timing predicate, the `#fps` keyboard ownership, the plan signature split, the File handler order and the pointer and keyboard browser checks remain covered.
- The docs and plan are unchanged from `44d3bb51`. The `README.md`, `use.html`, `more.html`, `feature-availability.md` and `series-open.md` claims remain accurate for the reachable states. The README timing sentence is true against the prior gated receipt, but its insertion is the cause of D1.
- The boundary is unchanged. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.
- The isolated copy was restored after the mutation. The restored copy passes 26 `page-playback` cases.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and is planned after the review reports are staged.
- The full Rust crate suite was run this pass and is red on D1. Passes 4 and 6 recorded only the focused `play_uses_the_file_frame_time`, so the pass-7 progress note's evidence line does not show a full-crate run. That gap is what let D1 reach pass 8.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. AC8 is separate.
- D1 blocks. It is a one-paragraph README rewrap or one-line assertion update plus a full crate rerun, not a design change. The two nitpicks do not block.
- This pass is a bounded review of the pass-7 delta and adjacent transitions, not completed acceptance or sprint readiness. Codex records the review.
