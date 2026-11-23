# S48 whole-sprint review, showcase viewer stories (reviewer B)

Tree: `/private/tmp/ocelli-s48-integration`, staged tree
`a72a12616877529149443cc75fd679dcb558fb9a`, diffed against `6134e92e`. The
worktree HEAD is `c1dd2731`, the integration commit. No conflict markers
remain in the staged files. Nothing in the tree was edited.

## What I ran

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer` (own target dir) | 588 passed, 0 failed, 0 ignored |
| `npx vitest run` | 81 files, 1791 tests passed |
| Duplicate top-level declaration scan of `page.html` (TypeScript parse of the inline script, base `6134e92e` against head) | 0 parse diagnostics, 0 duplicates, 931 statements, 272 new names, none removed |
| The same scan on `decode-worker.js`, `render-worker.js` and `mark-documents.mjs` | 0 duplicates each |

I did not run the browser suites. The per-story AC audit was split across
three read-only sub-readers. I re-checked every finding below that is marked
Defect myself.

## Story status

| Story | Ledger | Evidence supports | Open or partial ACs |
|---|---|---|---|
| F-202 | pending | pending, not completable | Open: AC8, AC13, AC16, AC19, AC21, AC22, AC23, AC25, AC26, AC28, aspect obligation 8. Partial: AC1-3, AC5-7, AC9-12, AC14, AC15, AC17, AC18, AC20, AC24, AC29-31, AC34, AC35, aspect obligations 5 and 6. `tests/remote_route.rs`, `OCELLI_TEST_ARMING` and the trap probes do not exist |
| F-245 | in-progress | in-progress, not completable | AC8 open, and its prepared inputs under `/private/tmp/S48-F245-*` are now empty. AC5 needs a receipt on this tree. AC7 regressed: `README.md:359` |
| F-241 | in-progress | in-progress, not completable | Open: AC18, AC22, AC24, AC27. Partial: AC9 (inspector), AC12, AC13, AC14, AC15 (the `.106` second view falls through at `h264.rs:1101`), AC17, AC20, AC21, AC23, AC25, FV10, FV11. FV12 and AC10 are at risk from defect D2 |
| F-247 | pending | local half done, remote slice 6 not started | Open: AC12, AC14, AC15, AC19, AC24. Partial: AC8 (no colour-frame route or browser byte case), AC13 (the tile leg checks only cell 0), AC17, AC18, AC20, AC22, AC23 |
| F-248 | pending | completable now | AC11 (gate) and AC19 (bench) remain. AC13 is weak (caption only, reset masked by a series click) |
| F-249 | pending | completable now | No code AC open. AC16's second half needs the gate. Needs a closing pass on the slice-4 nits and the headers-order follow-up (S1 to S3) |
| F-250 | pending | code complete, not closable yet | Partial: AC5 (no receipt), AC9 (no case where the sheet is opened on a remote-owned cell), AC10 (no no-log contract on `compare_json`). No implementation review on record and no verify-ledger entry. F-249 must close first |
| F-263 (phase 1) | pending | closable after three fixes | Defects D3, D4 and S2 below. Open: P1-AC5, P1-AC14 (both carried). Partial: P1-AC6, P1-AC7, P1-AC8, P1-AC11, P1-AC13, P1-AC15, P1-AC17, SH-AC1, SH-AC4. The P1-AC4 record contradicts itself: the plan's "Phase 1 close" still lists the LivewireScissors comparison as open |
| F-265 | pending | closable once F-202 and F-245 close | AC25 (gates, and the render size moved through `cpu_resize.rs`), AC26 (the More row says Implemented while the comparison is pending). Partial: AC4, AC16, AC23, AC24. LLD not written |
| F-274 | pending | closable | Browser rerun on this tree. Mutation catalogue to re-derive for copy-at-commit. AC13 partial. AC10 and AC16 no longer discriminate as designed |
| F-275 | pending | closable | Rerun `auto.mjs` and the `preview.rs` pin. Its evidence predates F-280's `askSeriesWindow` retry edit. Pass-2 nits N1 to N4 are open |
| F-277 | in-progress | carry | AC1 to AC10 and AC3b all open. No F-277 code is in the tree. The prototype directory `/private/tmp/S48-F277-prototype-before-baseline` holds no files, although the progress note says it was preserved with a SHA-256 manifest |
| F-280 | pending | closable | Browser rerun, the owed catch-site mutation run, the OQ4 ruling, and declaring the remote per-frame window replay (see S3) |

## Interaction findings

### Defects

**D1. A remote frame with a shutter or overlay draws unmasked, and the page says nothing about it.** The locations are `page.html:4221-4232` and `page.html:4228`.
- **What the code does.** The toggle handler writes "Overlays and shutter on the remote route wait for F-202." to `#remote-state`, and only when the reader presses the overlay toggle. F-202 is now in the tree, so the sentence names the wrong blocker. The real blocker is F-247's own slice 6. The sentence also puts a story ID in product copy, which F-202 AC13 forbids.
- **Failure scenario.** A DICOMweb instance carries a Display Shutter, or an overlay plane in group 60xx. The local route draws it masked. Display draws the same instance on the remote route with the shuttered region visible. There is no corner notice, the overlay toggle stays "active", and nothing tells the reader the shutter was not applied.
- **Why it matters.** The same instance shows different pixels depending on its source, with no warning. That is the quietly-wrong-pixel class. The remote route should name the missing mask whenever it draws a frame whose facts carry one, not only when the toggle is pressed.

**D2. The folder video suite still expects MPEG-2 to be refused.** The locations are `examples/folder-viewer/tests/browser/video.mjs:20`, `:234` and `:244`.
- **What the code does.** The cases `video_mpeg2_es` and `video_mpeg2_ts` assert `/MPEG-2.*F-242/` on the notice, and assert `codec !== "mpeg2"` for any painted case.
- **What changed.** F-242 now decodes MPEG-2 locally (`video_source.rs:947-1000`), and `more.html:184` says so.
- **Failure scenario.** On CI's `video-browser` job (`.github/workflows/ci.yml:422`), the MPEG-2 cases paint and the suite goes red.
- **Gate coverage.** `gate --sprint` went green because this folder suite is not among its arms. The library video suite is a different file. This is an F-241 and F-242 interaction that neither slice review saw.

**D3. F-263 writes the circle's Area NUM in `mm`, not `mm2`.** The locations are `mark-documents.mjs:322` and `:339`.
- **What the code does.** One `geometryUnit` serves Perimeter, Area and Radius alike. The coded unit table has `mm2` (`:102`).
- **The test pins the error.** `an_added_reference_unit_codes_the_statistics_nums` asserts `["mm","mm","mm"]`, so it holds the wrong unit in place.
- **Failure scenario.** The reader saves marks. A TID 1500 consumer reads an area of 28.27 in millimetres. The number is right and its unit is wrong, inside a document that leaves the viewer.

**D4. F-263's spline gesture refuses a Catmull-Rom edit because an earlier B-spline exists.** The location is `page.html:9500-9505`.
- **What the code does.** The loop returns the B-spline refusal at the first B-spline in the image's list, before any distance or target check.
- **Failure scenario.** An image holds a B-spline and then a Catmull-Rom spline. A Shift click or delete click on the Catmull-Rom is refused with "The B-spline refuses control point add and delete."
- **Test coverage.** No test covers the refusal.

### Smells

**S1. `remoteState(text)` takes one argument, but 11 call sites pass a second `true`.** Examples are `page.html:2897`, `:3534`, `:3540`, `:3544` and `:3589`, and the definition is at `:2246`.
- Whatever that flag was meant to do (an error styling, or a persistence rule), it is silently dropped.
- Either the definition lost a parameter in composition, or the callers carry a dead argument. Each reading needs a ruling.

**S2. Two smaller F-263 issues.**
- **Wrong library sentence.** `splineGesture` shows `ETDRS_LIBRARY` (`page.html:9496`, constant at `:9394`) when the library is missing. That sentence names the ETDRS grid, not the spline control.
- **Live spline scale.** The Cardinal scale is read live from `#spline-scale` and never stored on the note (`page.html:9328-9335`). Editing an existing spline after changing the input silently changes its scale.

**S3. The window owner differs between a local cell and a remote cell, and the difference is undeclared.**
- **Local cell.** F-280's ruling D1, quoted at `page.html:8470-8477`, keeps a window choice with the viewport across image moves.
- **Remote cell.** `remoteFactsRelay` calls `remoteInitialPresentation` (`page.html:3064`, `:3521-3530`) on every accepted frame. That call replays the frame's facts window and resets the camera, so a W/L drag is lost at the next scrub.
- **Which plan says what.** F-202's plan (line 3002, "each accepted record supplies its own window and invert") intends the remote behaviour. F-280's plan is about one owner and does not declare the remote exception.
- **What is needed.** The two plans need one sentence that names the difference. It should also be named in use.html, because a reader who drags W/L and scrubs sees different behaviour on the two sources.

**S4. A MONOCHROME2 MPEG-2 file in the folder viewer is labelled colour by the page.**
- **Where it comes from.** `prepareVideoRow` (`page.html:1772-1775`) sets `colour: true, monochrome: false, windows: []` on every video row. F-242 now draws a MONOCHROME2 MPEG-2 file's Y plane (`video_source.rs:161-187`).
- **Effects on other stories.** The histogram answers "This image is colour" (F-248, `page.html:12520`). The window link gives it the colour state copy rather than numbers (F-274, `page.html:13427-13438`). The window list offers no window.
- **Assessment.** No pixel is wrong, but the sentence is false and no story owns the case.

**S5. Video frames never get a shutter or overlay mask.** The locations are `preview.rs:901-905` and `:1010-1015`, which set `mask: Ok(None)`.
- **Gap.** PS3.3 does not exclude the Display Shutter module from a video IOD, and the page shows no refusal.
- **Owner.** F-247's plan is silent on video, and F-241's plan does not name it either. One named line is owed in one of the two.

**S6. F-265's GPU-free boundary check is vacuous.** At `waveform-boundary.mjs:221`, `wrap.gpu` is accepted either way, and the positive control is not run. As a result, the zero `requestAdapter` count can never go red.

**S7. F-247 AC13's tile leg asserts only cell 0 of a 2 by 1 layout** (`overlays.mjs:314-320`). A cell 1 that ignores the page-wide toggle would pass.

### Nits

- **N1.** `use.html:997` opens with "F-263 phase 1 extends ...", a story ID in product copy. It also says "angle" where it means the Cobb angle.
- **N2.** `histogram.mjs` AC21 reads the request count only after the fault note appears, so a request sent before the note is not seen.

### Checked and clean

- **Shared controls refuse or route by owner.** Every toolbar control, keyboard path and mark control checks `signalDisplayed && !remoteOwns`, then `remoteOwns`, then `remoteLocalAction`, in that order (`page.html:4167-4300`, `onKey`, `setTool`, `chooseRow`, `chooseWindow`, `zoomCentre`).
- **Window link.** It skips remote and waveform cells in both directions (`page.html:13419`, `:13427`).
- **Zoom link and scroll or reference lines.** The zoom link skips remote cells (`:13496-13499`). Scroll and reference lines skip remote cells (`:13280-13287`).
- **Histogram.** It refuses a remote cell through `histogramTarget` and re-arms on `remoteRelease` (`:2216-2224`). A local waveform commits no grey, so the drawn gate never opens.
- **Compare.** It lists a remote frame as its own choice and refuses it by name before any fetch (`:12037`). Remote Headers calls `openCompare(null)`.
- **Headers.** They route a remote-owned cell to `openRemoteHeaders`. Local video Headers keeps the out-of-order notice after preparation, which was the integration repair in `serve.rs:2716-2728`, and it is tested.
- **Page exit.** `pagehide` retires waveforms, closes video, disposes the remote pair, clears the histogram timer and empties `openFiles`, in one place (`:2029-2048`).

## Patient-data safety

**Verdict: clean on the new paths.**
- **Console.** There are no `console.*` calls in `page.html`, `decode-worker.js`, `render-worker.js` or `mark-documents.mjs`. No logging line was added anywhere in the staged diff of `examples/folder-viewer/src`, `crates/ocelli-wasm/src`, `crates/ocelli-dicom/src` or `packages/core/src`.
- **Native output.** `serve.rs` writes only the listen address and profile timings (`:251`, `:3123`).
- **Remote errors.** These carry codes only: `remoteError` (`:2250-2259`), and decode refusal "Code N" (`:3021`).
- **Metadata output.** Remote metadata rows go only to the sheet's DOM, through `textContent`. The `metadata_rows_json*` and `headers_json*` doc comments forbid logging them.
- **Compare.** Statuses are fixed constants (`:1296-1306`). Copy places values on the clipboard only on a user click, and `more.html:179` documents that.
- **Waveform.** Readouts are numbers only.
- **One judgement call.** The DICOMweb pick list labels its buttons with study, series and instance UIDs (`:2305`, `:2318`, `:2331`). That is pre-existing F-245 UI, not logging. F-250 AC10's missing no-log contract on `compare_json` is a documentation gap, not a leak.

## Docs verdict

**Not truthful yet.** Each of these sentences is false on this tree:
- **`README.md:359`** says "Remote images are not displayed yet". Display has drawn a fetched instance since F-202, and `more.html:177` and `:183` say so. This regresses F-245 AC7.
- **`more.html:159`, `:278` and README `:172`** say F-247's remote route "waits for F-202". F-202 is composed in the tree, and the wait is F-247's own slice 6.
- **`README.md:316`, `use.html:534`, `more.html:184` and `:581`** call F-241 the "unintegrated F-241 candidate". It is composed in this integrated tree and draws in the folder viewer, so "unintegrated" no longer holds. The status should say in-progress, with its open rows.
- **`more.html:183`** gives F-202 as Partial and names none of the gaps that F-202 AC13 requires.
- **`more.html:162`** gives F-265 as Implemented while the measured comparison is pending. It also omits the caliper and the cornerstone first-group behaviour that the 2026-11-14 operator decision asks for.
- **`more.html:155`** omits the spline and livewire save, which `use.html:997` claims.
- **No per-story rows on `more.html`.** F-274, F-275, F-277 and F-280 have none. They appear only in the S48 roadmap row (`:215`). If "a row per story" is the rule, these four are missing. README `:397-411` and `:767-781` describe the window link and the pooled window correctly.
- **Implemented while pending.** `more.html` says Implemented for F-247 (local half), F-248, F-249 and F-250 while the ledger says pending. Plan Q3 allows this for F-249. For F-247, "Implemented" over a route that does not apply the mask is too strong, per D1.

## Verdict

**Not ready to close the viewer half of S48.**
- **Must fix before close:** D1 to D4. D2 turns CI's `video-browser` job red. D1, D3 and D4 are user-visible wrong output: unmasked remote pixels with no notice, a wrong SR unit, and a wrongly refused edit.
- **Docs:** the stale sentences above.
- **Stories:** F-248, F-249, F-274, F-275 and F-280 look closable after their reruns and closing passes. F-250 follows F-249. F-263 phase 1 follows D3, D4 and S2. F-265 follows F-202 and F-245. F-202, F-241, F-245 and F-247 have open ACs. F-277 should be carried.
- **Smells:** S1 and S3 need a ruling before the per-story closes, because each is two stories disagreeing about one piece of page state.
