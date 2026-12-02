S49 LLD pass 2: 0 defects, 0 smells, 1 nitpicks.

Commits reviewed: 2f8a5f76 (F-252's fixes against `.claude/reviews/F-252-lld-pass-1.md`) and c3d864d5 (the stories' fixes against `.claude/reviews/S49-lld-stories-pass-1.md`), judged from `git show` and the tree at c3d864d5. Every added or changed sentence was checked against the crates, `packages`, `examples/folder-viewer` and the workers, and the cornerstone3D 5.8.2 source in `tools/oracle/node_modules` where a sentence makes a parity claim.

Commands:

- `bin/ocelli.sh gate docs`, with `CARGO_TARGET_DIR` in the reviewer's scratch: exit 0, ALL GREEN.
- `python3 scripts/prose_check.py`: exit 0, clean over 2213 files.
- The added lines of both commits hold no em-dash and no semicolon.
- An index script (`rev-lld-p2/idx.py` in the reviewer's scratch) compared every `docs/lld/README.md` row's F-IDs cell with that file's own `**F-IDs that contributed:**` line, in order. 32 rows, 32 files, 0 mismatches, no row without a file and no file without a row.

## F-252 pass 1 findings

- D1 fixed. viewport.md now says the `/cursor` route converts its answer with `ImagePoint::from_index` inside `cursor.rs` (line 189), and the page places that point through `imageToClient` without shifting it. `drawCursorStack` in page.html (17543) does exactly that.
- S1 fixed. The viewport.md, volumes.md, public-api.md and feature-availability.md rows name F-252, and the viewport.md and volumes.md Area cells name the linked cursor and the follow rule.
- S2 fixed. The "Linked viewports" opening now names the stack cursor, `point_on_plane`, `locate_on_plane` and `nearest_slice_to_point`, and says F-209 added the link geometry and F-252 the cursor.
- S3 fixed. The public-api.md parity sentence names two departures. Both are true against 5.8.2: `calculateMinimalDistanceForStackViewport` walks out from `getCurrentImageIdIndex` and breaks on the first increase, and `ReferenceCursors.js` lines 188 to 191 draw four arms around a centre gap. See N1.
- N1 fixed. viewport.md and volumes.md both say `within_display_threshold` is strict, matching `distance_mm.abs() < DISPLAY_THRESHOLD_MM` at `sync.rs:46`.

## S49 stories pass 1 findings

- D1 fixed. render-graph.md and viewport.md now say F-246 changed nothing on the GPU route, and that the route has taken a mode since F-194. `set_stack_interpolation` (`graph.rs:3062`) writes the mode into `scale.y`. The shader branches on the lane at `graph.rs:805` and blends up to four `textureLoad`s for Linear. The refusals are `InterpolationUnavailable` for a mode the tier does not offer and `SecondInterpolant` for Linear on an orthographic plane (`graph.rs:3085` to 3090). No code under `examples/folder-viewer` calls the setter. Its only mention is a code sample in `more.html`, so "the display route does not drive that setter" holds.
- D2 fixed. Every index row now matches its file, as the script above confirms.
- D3 fixed. Each sentence now matches `detect` and `demux` (`video/mod.rs:668` to 736). Start codes 0xBA and 0xBB give a program stream. 0xBC and up give bare PES. 0xB9 is `Malformed`. 0xB3 is `Mpeg2Es` for MPEG-2 and `CodecMismatch` otherwise. Annex B needs `forbidden_zero_bit` 0 and a non-MPEG-2 codec. Anything else is `UnknownContainer`. `Mpeg2Es` and `AnnexB` share `annexb::demux` through the catch-all arm. The transport stream sentence matches `sample_data`, which reads `reassembled` when it is present and `input` otherwise.
- S1 fixed. "seek uses `starts_decode`, never `stss`" is true. `HEAD_STARTS` comes only from `sample.starts_decode` (`ocelli-wasm/src/video.rs:1064`), `random_access_in` reads those heads, and the container's `random_access` (`stss`) feeds no seek path outside tests. `mp4.rs:418` sets `starts_decode` from the sample head.
- S2 fixed. series-open.md records that the optional display headers and the extent facts went to viewport.md.
- N1 fixed. The heading now reads "the three that are refused", and the `YBR_PARTIAL_420` row names `VideoPlanesRequired`, which `color.rs:1141` returns.
- N2 fixed. The cache key sentence now reads as one fallback chain: override, then preset, then `colour`, then the file key and series header. That matches `cacheKey` at page.html 7637 to 7642.

## Housekeeping

Last updated is 2026-12-02 on every edited file: cache, codecs, pixel-pipeline, render-graph, series-open, viewport, volumes and public-api. README.md has no date line of its own. Neither commit appends a history section.

## Nitpicks

N1. The public-api.md F-252 sentence says the two departures are "named beside their sections". The scan departure is, in viewport.md's `nearest_slice_to_point` entry. The full-span lines in place of the four-arm cursor are named only in this sentence, and no viewport.md or volumes.md section mentions F-088's lines or the four arms. The sentence still names both departures, so D14 is met, but the pointer is only half true. Either drop "named beside their sections" or add one clause on the line style to viewport.md's folder-viewer cursor paragraph.
