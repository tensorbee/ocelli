# F-248 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d` (tree `328e0879`), with the story's
material located through the plan's file list and `git diff main..HEAD`, and
compared against the last worker review tree `022e8005` (forget-repair
independent pass 5) and the sprint review tree `a72a1261`.
**Author / reviewer**: implementation by GLM per the plan and its amendments.
Reviewer is an independent Claude microscope agent that authored none of the
F-248 code, plan or close-out edits.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

- What moved at integration. Every page function whose name holds
  `histogram`, plus `ensureFile`, `postFile`, `adoptGrey`, `applyGrey`,
  `togglePanel`, `showRemoteFrame`, `remoteRelease`, `paintTiles`, `showFault`
  and `faultShown`, compared between `022e8005` and HEAD. No `histogram*`
  function moved. `ensureFile` moved its posted-id lookup below the
  `openFiles` refusal (the operator's 2026-11-20 pagehide ruling, reviewed in
  the S48 rulings passes), and `remoteRelease` and `showRemoteFrame` gained
  F-249's `remoteHeadersRelease` and `syncChecksBadge` calls. None changes
  the panel's generation, token, drawn gate or refusal order. Between
  `a72a1261` and HEAD none of these functions moved.
- AC1 to AC4, AC10, AC14 to AC16 through the native fixtures, executed now.
- AC5 to AC9, AC13, AC17, AC18, AC20 and AC21 through `histogram.mjs`,
  executed now on rebuilt wasm and `@ocelli/core`.
- AC9 against the close-out remote corner notice: the notice is written to
  `corners.br` in `paintOverlays`, never to `#histogram-note` or
  `#remote-state`, so it cannot race the panel's remote sentence.
- AC12, the docs, read against the tree and the observed suite output.
- The close-out MONOCHROME2 video label as a cross-story case. Before it, a
  MONOCHROME2 MPEG-2 row was `colour: true` and the panel would have said
  "This image is colour", a false sentence. After it the row is monochrome,
  so the panel would ask `/histogram` once the frame is drawn. I drove both
  corpus rows to see which sentence a reader gets.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | HEAD, default `target/` | now | 0. measure 36 passed, including `histogram_image_bins_modality_values`, `histogram_edge_and_constant_frames`, `histogram_excludes_padding`, `histogram_region_walks_the_ellipse`, `histogram_enhanced_per_frame_rescale`, `histogram_monochrome1_counts_the_modality_values`, `histogram_region_matches_the_statistics_walk`, `histogram_refuses_colour_crossing_and_caps`. lib 297, including `histogram_route_refusals` |
| `node examples/folder-viewer/tests/browser/histogram.mjs` | HEAD, wasm, decode wasm and core rebuilt this pass | now | 0. Band rows `LINEAR_EXACT,0.00,256.00`, `LINEAR,49.50,149.50`, `LINEAR_EXACT,50.00,150.00`, `SIGMOID,50.00,150.00`, `LINEAR,0.00,256.00`, `LINEAR,256.00,256.00`, `LINEAR_EXACT,0.00,256.00`. Both cap literals. Remote "Histograms are not available on the remote frame." pagehide left 3 files held with no re-post |
| `npx vitest run examples/folder-viewer/src` | HEAD | now | 0. 8 files, 533 tests |
| Reviewer probe `scratchpad/rev-A/mono-video-probe.mjs` | HEAD, debug viewer, `video_mpeg2_es.dcm` and `video_mpeg2_es_mono2.dcm` | now | Colour row: painted, note "Histograms are available on monochrome images. This image is colour.", zero `/histogram` requests, which AC8 asks. MONOCHROME2 row: never painted, zero `/histogram` requests, empty note and caption |
| AC11 `gate viewer-browser`, AC19 bench | not run | none on HEAD | owned by the closing `gate --sprint` and the F-216 host |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- The More row (`more.html:161`) names monochrome frames from local sources,
  remote and colour frames unavailable, and the 4096 by 4096 walk limit. The
  `#histogram` section (`:456` to `:470`) describes the caption fields, the
  band, the refusals and the boundary demo's unchanged line. The nav mark at
  `:236` reads implemented. README item 10 (`README.md:735` to `:749`) matches
  the caption literal, the refusals and the remote no-request rule the suite
  observed. `use.html:871`'s `histogram` mention stays true.
- No story ID in the panel's product sentences.
- The close-out `REMOTE_MASK_UNAPPLIED` corner writes nothing the panel reads.

## Limitations and handoff

- A plausible concern, not reproduced: if a MONOCHROME2 video frame did
  paint, the `/histogram` route answers a frame evicted from the held cache
  with 409 `video-frame-required` (`serve.rs:2256`, `:3045`), and
  `askHistogram` would show that route body, "this video sample requires a
  decoded-plane upload", in `#histogram-note`. It is unreachable today because
  of the external defect below. Whoever repairs that defect should check the
  sentence the panel shows for a video frame.
- External, not counted against this story: `video_mpeg2_es_mono2.dcm` never
  paints in the folder viewer. `requestGrey` refuses any video reply whose
  `X-Ocelli-Channels` is not 3 (`page.html:7132` to `:7135`, also at `:7111`
  in `a72a1261`), the native MONOCHROME2 route serves one channel, and the
  cell shows "The video preview grid did not match its source." This makes
  `use.html:294`'s MONOCHROME2 sentence false in the folder viewer. It is
  F-242's (carried to S49) and no browser suite opens that row.
- The shared build lock was removed by hand once during this pass, see the
  F-280 final-tree record.
- Next owner: completion may proceed on this review. AC11 and AC19 remain the
  closing gate's and the equipped host's.
