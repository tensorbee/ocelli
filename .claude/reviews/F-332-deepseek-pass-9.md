# F-332 review, pass 9

**Reviewed**: staged tree `49485cd0eeb4aefc08b7b43266ba69f6cfe269c2`, confirmed by `git write-tree`. The delta from `8ebc5e15838063802a530bb3c2cb4dcd700cebe1` is two files, 72 insertions and 3 deletions: `README.md` (3 insertions, 3 deletions) and the staged pass-8 review report (+69). The review report is ignored as a diff. No other path changed. **Count correction**: the pass-8 report said 19 staged paths. The actual pass-8 staged set is 24 paths, as shown by `git status --short` at `49485cd0`. The pass-8 count of files reviewed in its own delta is unaffected.
**Author / reviewer**: Author is the F-332 implementation worker on `sprint/s55`, a separate DeepSeek session. Reviewer is this DeepSeek session, which did not author the staged material. The reviewer and author share a model family, so model-level independence is limited. Codex records this review. No source, state or staging was changed by the reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

Pass-8 D1 was the only open finding: the full Rust crate test failed because F-332's inserted README sentence reflowed the preferences paragraph, moving "section" off the "Check the **Mouse**" line and breaking the pinned assertion in `the_readme_explains_viewer_preferences`. The repair moves the timing sentence after the Mouse sentence. The README now reads "Check the **Mouse** section" on one line followed by "for a profile change the browser could not save.", which is the pinned wrap. The pinned assertion in `examples/folder-viewer/tests/preview.rs:1416-1424` is unchanged, so the test still holds the prose rather than being weakened to match the new wrap. `bin/ocelli.sh test ocelli-folder-viewer` now reports 196 passed, 0 failed, exit 0, with `the_readme_explains_viewer_preferences ... ok`.

The README claim itself is preserved. The paragraph still names the saved choices and their local scope, then the Mouse failure path, then the Playback timing mode that is not kept and returns to File timing on reload. The gated `preferences/default` receipt remains the evidence for the reload claim. AC1 to AC7 and AC9 remain covered. AC8 is external and is scheduled after the review reports are staged, so its missing equipped receipt is not counted.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | staged `README.md`, unchanged `preview.rs`, staged `page.html` | Executed now | exit 0. All 14 targets ok. The preview target reports 196 passed, 0 failed. `the_readme_explains_viewer_preferences ... ok`. |
| README wrap and pinned assertion | staged `README.md:65-68`, `preview.rs:1416-1424` | Read now | Both pinned strings are present by exact line break. The assertion is unchanged from `8ebc5e15`. |
| Mutation, restore the pre-repair wrap | prior pass-8 run on tree `8ebc5e15` | Prior receipt | 1 failed, 195 passed, exit 101. The repaired tree passes 196, so the test still fails on the old wrap and is not a rubber stamp. |
| Gate and recipe registration | prior pass-6 read of `bin/ocelli.sh` and `workflow-recipes.json` | Prior receipt | Unchanged by a README wrap. `preferences.mjs` is in `viewer-browser` and the `preferences/default` recipe runs it. |
| Focused Chrome and gated preferences browser runs | Prior receipt, `F-332-progress.md` | Prior receipt | Chrome 159.0.8154.112 printed `playback timing: OK`, and the gated preferences run passed. Not re-run this pass under the no-browser and no-GPU instruction. |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- Pass-8 D1 is closed. The rewrap puts "Check the **Mouse** section" and "for a profile change the browser could not save." back on the pinned lines. The pinned assertion was not edited, so the test still pins the prose. The full crate suite is green at 196 passed.
- The repair is minimal and confined to `README.md`. No source, test, plan or docs path changed since `8ebc5e15`.
- The README claims remain accurate. The saved choices and local scope, the Mouse failure path and the timing mode returning to File timing on reload are all still stated. The timing sentence now follows the Mouse sentence, which reads naturally.
- Pass-1 to pass-7 findings remain closed, including the waveform and remote refusals, the empty and loading sentences, the cross-file mode preservation, the finite-timing predicate, the `#fps` keyboard ownership, the File handler order, the narrowed `timingButtonTarget`, the focused ArrowRight step and the gated `preferences/default` coverage.
- The boundary is unchanged. No `wasm-bindgen` change, no pixels across the boundary, no render-loop allocation, no `unsafe`, no new trait, generic or `Box<dyn>`. Tier A, B and C keep the same controls and displayed pixels.
- The staged set is 24 paths. The pass-8 report's 19-path count is corrected here. That miscount did not change any pass-8 finding, because the delta it reviewed was enumerated by name.

## Limitations and handoff

- No browser or GPU run this pass. The browser evidence is the prior receipt in `F-332-progress.md`. AC8's equipped `gate viewer-browser` receipt is separate and is planned after the review reports are staged.
- No full gate profile was run. The crate suite is the gate that pass-8 D1 broke and the only one the README wrap can affect. The JS suite was green at 2706 tests in pass 8 and no JS path changed since.
- The focused `playback-timing.mjs` is not in the named workflow inventory. The gated `preferences/default` entry is the permanent coverage. The F-332 line is not a separate `F262_WORKFLOW_CASE` receipt. AC8 is separate.
- This pass is a bounded clean review of the README wrap delta, not completed acceptance or sprint readiness. Codex records the review.
