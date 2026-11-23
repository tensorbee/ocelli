# F-280 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d` (tree `328e0879`), with the story's
material located through `git diff main..HEAD` and compared against the last
worker review tree `340dde29` (F-280 independent pass 7) and the sprint review
tree `a72a1261`. Working tree clean apart from paths other participants were
writing during the pass (`docs/sprints/CURRENT_SPRINT.md` and two F-274 and
F-275 review files), none of which this pass touched.
**Author / reviewer**: implementation by GLM and the coordinator per the plan
amendments. Reviewer is an independent Claude microscope agent that authored
none of the F-280 code, plan or close-out edits.
**Result**: 1 defect, 0 smells, 1 nitpick

## Acceptance challenged

- What moved at integration. A function-level comparison of `page.html`
  between `340dde29` and HEAD over every F-280 function (`chooseWindow`,
  `still`, `copyWindow`, `resetView`, `onPointerUp`, `paintTiles`,
  `askSeriesWindow`, `ensureSeriesWindow`, `honourOwedDraw`,
  `supersededByChoice`, `fetchGrey`, `pumpMain`, `applyRegion`, `showFault`,
  `adoptGrey`, `remoteChooseWindow`, `chooseRow`, `resetViewports`,
  `loadSeries`, `fileWindowNumbers`, `refreshFrameWindows`, `applyGrey`,
  `showIndex`, `blankViewport`, `remotePrepareActivation`) shows four changed:
  `adoptGrey` (F-247's overlay and shutter fields), `chooseRow` and
  `remoteChooseWindow` (the close-out `remoteState` second-argument removal,
  text unchanged), and `pumpMain` (the operator-ruling pagehide break). None
  changes the commit rule, the epoch, the census or the owed-draw tag. Between
  `a72a1261` and HEAD none of these functions moved.
- `pumpMain`'s new `vp.mainAbort.signal.aborted` break, checked against every
  abort site: `showIndex` renews the controller before its pump, the hidden
  and layout sites bump `loadToken` so `moved()` handles them first, and
  `remotePrepareActivation` keeps the token, so its pump now stops instead of
  re-asking, and `remoteRelease` redraws through `showIndex`, which renews.
  No local window commit is lost.
- AC18, the census and the routed pins, executed now.
- AC4, AC5, AC6, AC10, AC12, AC13, AC16, AC17, AC20 and the owed-draw
  controls, executed now in `window.mjs`.
- The pass 7 owed mutation: the catch-site `honourOwedDraw(vp)` in
  `chooseWindow`'s refusal exit removed, `window.mjs` re-run.
- The 2026-11-23 remote-window amendment against the user docs and the LLD.
- The close-out MONOCHROME2 video label against the window path. A
  MONOCHROME2 MPEG-2 row is now `monochrome: true` and so auto-eligible, so I
  drove it in Chromium to see whether the F-280 entry point is reached on it.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | HEAD tree, default `target/` | now | 0. preview 163 passed, including `the_window_fields_are_written_only_by_the_entry_point_and_the_declared_resets`. lib 297, measure 36 |
| `node examples/folder-viewer/tests/browser/window.mjs` | HEAD, wasm, decode wasm and `@ocelli/core` rebuilt this pass | now | 0. Held drag then preset `WW 1500  WL -600  Lung` held 1, refused drag kept `WW 460  WL 80  manual` and retried, invert during held trial grey 172 and 255, owed draw after refusal with the trial held view 1 grey 128 and 0, copy survives focus change 2 copied requests |
| Mutation: catch-site `honourOwedDraw(vp)` removed (`page.html:8559`), `window.mjs` | HEAD plus one-line edit, reverted by re-applying the original text, `git diff` on page.html empty afterwards | now | 1. "the viewport names view 1 but paints another image: the trial held across the release ended in the refusal exit and nothing re-issued the owed draw, so the old frame stayed on screen". This is pass 7's owed run, and it is red for its named reason |
| `F202_VIEWER_BINARY=<release> node .../remote-display.mjs` | HEAD, release viewer | now | 0. Covers the remote fold's committed-state invariant, `hiddenCorners` true and the new mask notice on `br` |
| `npx vitest run examples/folder-viewer/src` | HEAD | now | 0. 8 files, 533 tests |
| Reviewer probe `scratchpad/rev-A/mono-video-probe.mjs` over `corpus/data/synthetic/video_mpeg2_es_mono2.dcm` and `video_mpeg2_es.dcm` | HEAD, debug viewer | now | Colour control paints, a W/L drag commits `WW 332.8  WL 179.2  manual`. The MONOCHROME2 row never paints (see Limitations), so a W/L drag on it reaches no commit, `windowChoice` 0 |
| `auto.mjs`, `preferences.mjs`, `colour.mjs`, `worker.mjs`, `window-link.mjs` | not run this pass | none on HEAD | their F-280 files are byte-identical to `340dde29` and the functions they drive did not move, but no receipt exists on this tree |

## Defects

### D1, the docs state the one-owner rule without the remote exception the plan now declares

**Where**: `examples/folder-viewer/src/more.html:192` (the F-280 row, added
at close-out) and `docs/lld/viewport.md:150` to `:160`.
**What**: the More row reads "A window choice keeps with the viewport that
owns it across image moves", and the LLD says "a window choice belongs to the
viewport ... so a choice held across an image move commits onto the image the
viewport shows now", then folds the remote choice into the same entry point.
Neither says that a remote cell does not keep it. On a remote cell every
accepted frame reply runs `remoteFactsRelay`, which ends in
`remoteInitialPresentation(pair, owner)` (`page.html:3070`), and that
function replays `remoteWindowFromFacts(owner.facts)` and resets zoom and pan
(`page.html:3527` to `:3536`).
**Trigger**: Display a multi-frame DICOMweb instance, W/L drag in the remote
cell, step one frame. Expected per the docs: the dragged window stays.
Actual per the code: the next frame draws at its own facts window.
**Why it is wrong**: the plan's "Lead amendment on the remote cell's window,
2026-11-23" says the one-owner rule applies to local cells and that "the
exception is declared here rather than left implicit". It is declared in the
plan only. The microscope rule makes a false sentence in `more.html` a
defect, and the S48 viewer review's S3 asked for the reader-facing sentence.
**Evidence**: code read on HEAD of the two sites above. Not driven in a
browser this pass, because `remote-display.mjs` has no drag-then-step case.
**Scope and regression**: present on HEAD, docs only. The smallest fix is to
end the More row's first clause with "on a local cell. A remote cell draws
each frame at that frame's own window, so a window drag there lasts until
the next frame step", and to add the same sentence after the remote-fold
sentence in `viewport.md`. No test change is owed by this finding.

## Smells

None.

## Nitpicks

### N1, the More row's open-work clause will be stale at completion

`more.html:192` says "its browser rerun, its owed mutation run and an open
operator ruling are still open". The owed mutation is now run (above, red for
its reason). The completer should drop the clause, or the part of it that is
done, in the completion diff rather than leave it for the next pass.

## Verified clean

- The four window-field writes and the census, by the passing contract test.
- The entry point and `still()` are byte-identical to the pass 7 tree, as are
  `honourOwedDraw`, `supersededByChoice`, the trial no-join hunk in
  `fetchGrey`, and `paintTiles`' settled-tile skip.
- Pass 7 N1 is applied: `window.mjs:1770` now waits on the page's own
  `owedDraw`, `mainBusy` and `trialInFlight` before releasing the trial.
- The close-out `remoteState(..., true)` removals: `remoteState` takes one
  argument (`page.html:2252`), every removed `true` was dead, and the
  sentences are unchanged.
- README's refusal sentence (`README.md:484` to `:488`) matches the routed
  drag, Reset and copy behaviour the window suite observed.
- The `use.html` no-change decision of the plan still holds: no sentence there
  describes window commit ordering.

## Limitations and handoff

- Five F-280 browser files were not rerun on this tree, see Evidence. The
  closing `gate --sprint` owns them.
- D1's remote replay is code-read, not driven.
- External, not counted against this story: `video_mpeg2_es_mono2.dcm` never
  paints in the folder viewer. The page's `requestGrey` refuses any video
  reply whose `X-Ocelli-Channels` is not 3 (`page.html:7132` to `:7135`, the
  same check at `:7111` in `a72a1261`), and the native MONOCHROME2 route draws
  one channel, so the cell shows "The video preview grid did not match its
  source." This makes `use.html:294`'s "A MONOCHROME2 file draws its Y plane
  through the monochrome chain" false in the folder viewer. It predates the
  close-out label change, no browser suite opens that corpus row, and it
  belongs to F-242 (carried to S49). Recorded here because the close-out
  label made such a row reach F-280's monochrome window path, which is
  therefore unexercised on video.
- During this pass the shared build lock directory was removed once by hand
  after I killed a hung probe, within about a second of my own background
  `rmdir`. `ls` showed no lock afterwards. If another reviewer had acquired it
  in that second, its serialization was broken for one run.
- Next owner: the completer applies D1's two sentences, then a fresh pass
  reviews that doc diff.
