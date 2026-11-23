# F-274 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d`, story material landed in the integration commit `11ff810a`. Read on HEAD: `copyWindow` and `fileWindowNumbers` in `examples/folder-viewer/src/page.html` (13449 to 13531), `chooseWindow` (8481 to 8595), `resetView` (8260 to 8296), the `link-window` sentence (1265), `window_rows` in `examples/folder-viewer/src/preview.rs` (4215 to 4249), `examples/folder-viewer/tests/browser/window-link.mjs`, the AC12 and AC13 pins in `tests/preview.rs`, README 395 to 420, more.html 189 and `docs/lld/viewport.md` 334. Unstaged paths present during the pass and not part of this review: `docs/sprints/CURRENT_SPRINT.md` and `examples/folder-viewer/src/render-worker.js`, both modified by another participant.
**Author / reviewer**: story authored by GLM through OpenCode. Reviewer is an independent Claude microscope pass in a fresh context. It wrote none of the story material.
**Result**: 0 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **The integration shape against the plan.** F-280 turned `copyWindow` into a per-target `chooseWindow(vp, ..., { propagate: false })` that runs after the source's own commit, which is copy at commit. The override branch writes `from: "manual"`, which is F-279 AC1. The numeric branch still sends `shown.center`, `shown.width` and `shown.fn` from `fileWindowNumbers(image, source)`. `fileWindowNumbers` matches the plan's code byte for byte, the empty-`fn` guard included.
- **The viewer review's concern: do AC10 and AC16 still discriminate a drawn-window read?** With copy at commit, the trial grey is cached before `showIndex`. The drawn window then plausibly equals the record when the copy runs, so the browser cases alone may no longer reject that wrong implementation. I checked whether the rejection moved to the sandbox self-test. Mutant M8 makes `fileWindowNumbers` take the drawn function, and the self-test goes red on `record-not-drawn`.
- **AC12, the empty-`fn` pin.** Mutant M6 weakens the `if (!entry.fn) return null` guard, and `the_page_offers_a_folder_picker` goes red.
- **AC1 to AC18, except the retired AC15,** were replayed in Chromium on this tree.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-folder-viewer --test preview` | HEAD | now | 0, 163 passed, including `the_page_offers_a_folder_picker`, `the_page_links_viewports` and `the_page_draws_a_series_at_its_automatic_window` |
| `node examples/folder-viewer/tests/browser/window-link.mjs` (self-test) | HEAD page text | now | 0. "selftest: 12 controls green, old copyWindow red at [auto-row, colour-state-copy, invert-geometry, numeric-pair, override-copy, per-frame-row, preset-gate, record-not-drawn, refuse-preserves, remote-owner]". The "labelled close failure" stack in the log is the suite's own cleanup control |
| `node .../window-link.mjs --browser --viewer target/release/ocelli-folder-viewer` | release binary rebuilt at 09:56 from HEAD | now | 0. All 13 cases green, including `recovery`, `preset-then-reset`, `per-frame-source` and `held-reset-copy-at-commit` |
| `node .../auto.mjs` | same binary | now | 0. `linked: ... after Reset "WW 116.49986  WL 64.24994  manual"`, which is AC18 |
| `node .../colour.mjs` | same binary | now | 0. The AC8 and AC11 colour assertions hold |
| M6: `if (!entry.fn) return null;` changed to `if (entry.fn === 12345) return null;` | page.html, reverted with an edit | now | 101, `the_page_offers_a_folder_picker` FAILED |
| M8: `fn: knownFunction(String((view.shownWindow && view.shownWindow.fn) \|\| entry.fn))` | page.html, reverted with an edit | now | 1. The self-test reports `record-not-drawn`: "built ... fn LINEAR, wanted ... LINEAR_EXACT ... not the drawn" |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, "VOI function as numbers"
`README.md:409` to 410 and `examples/folder-viewer/src/more.html:189` say the copy sends the "centre, width and VOI function as numbers". The function travels as its name in `X-Ocelli-Window-Function`. A clearer wording is "the source's centre and width as numbers, with its VOI function".

### N2, the More row's evidence clause goes stale at close
`more.html:189` says "its browser rerun and re-derived mutation catalogue are still open". In this pass the browser suite ran green on this tree, and the self-test carries a copy-at-commit mutation list that M8 confirms. The row is Partial and the ledger is `pending`, so it is not false today. `/complete-feature` step 10 should restate it.

### N3, where the AC10 and AC16 discrimination now lives
The plan records AC10 and AC16 as browser evidence against a drawn-window read. On this tree that rejection rests on the sandbox `record-not-drawn` control (M8). The plan's evidence row could name that control, so a later reader does not count the browser cases as the discriminator.

## Verified clean

- Each branch of `copyWindow`:
  - The remote and waveform skips in both directions.
  - The kind guard.
  - The preset gate through `presetOffered`.
  - The colour state copy as `{ index: 0 }`.
  - The numeric branch from the record.
  - The `continue` when no pair can be named.
- `fileWindowNumbers`: the auto entry's text is sent verbatim under LINEAR_EXACT, the finite and positive-width guards hold, and so does the empty-`fn` refusal.
- `window_rows` writes `frame_voi_function(...)`'s label, or `""` on refusal, without emptying the list.
- The `link-window` sentence (1265) states the numeric rule. The README paragraph, including Reset, a refusal that leaves targets alone, the preset gate, the same-kind rule, kept inversion and the colour Reset, agrees with the code and the browser observations.
- The integration commit added the more.html F-274 row. Its Partial mark matches the ledger, and no em-dash or semicolon appears.

## Limitations and handoff

- AC13's open part, per the viewer review, was not re-examined beyond the green pin.
- The whole `viewer-browser` gate was not run. Sprint verification owns it.
- This is a bounded clean review of the final tree, not a story close. The other participant's unstaged edits were left untouched.
