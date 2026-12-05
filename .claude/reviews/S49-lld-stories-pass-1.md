S49 LLD stories pass 1: 3 defects, 2 smells, 2 nitpicks.

Scope: commit b67b141e only, judged from `git show b67b141e` and the tree at
that commit, never the working files. Every claim was checked against the
crates, `packages/core`, `examples/folder-viewer` and the worker scripts at
that commit.

Commands:

- `bin/ocelli.sh gate docs` with `CARGO_TARGET_DIR` in the reviewer's scratch: exit 0, ALL GREEN.
- `python3 scripts/prose_check.py`: exit 0, clean over 2212 files.
- The commit's added lines hold no em-dash and no semicolon.

## Defects

**D1. render-graph.md and viewport.md say the GPU stack pass takes no interpolation mode, and it does.**
`render-graph.md`'s new section "The CPU raster's interpolation mode, F-246"
ends: "The GPU render graph takes no mode. The stack pass samples through
`textureLoad`, no sampler state decides anything, and no interpolation
uniform exists on any GPU route." `viewport.md`'s new section ends: "The GPU
stack pass takes no mode: its `textureLoad` sampling is unchanged on every
tier." Both are false. F-194 (commit fb1381dd) gave the GPU stack pass a mode:
`RenderGraph::set_stack_interpolation` in `crates/ocelli-render/src/graph.rs:3062`
writes it into the camera uniform's spare lane `scale.y` (`DeviceCamera`,
`graph.rs:414`), the stack shader branches on it and blends four
`textureLoad`s for Linear (`graph.rs:805` onward), and `GraphError` carries
`InterpolationUnavailable` and `SecondInterpolant`. The same file's own rule
near its top, "Stack sampling is nearest or linear. The mode is the spare
camera lane `scale.y`", now contradicts the new section. What is true is
narrower: F-246 changed nothing on the GPU route and the folder viewer's
display route does not drive it. Rewrite both closing sentences to say that.

**D2. Index rows for files this commit edited still omit the commit's own stories.**
`docs/lld/README.md` says "If you edit an LLD file, edit its header line and
its row here in the same hand." Against each file's F-IDs line at b67b141e:
the `codecs.md` row was edited and still lacks F-270, and the `cache.md`,
`viewport.md` and `feature-availability.md` rows were edited and still lack
F-203. Both are stories this commit covers. `build-targets.md` was edited for
F-247 and its row was not touched at all, so it still lacks F-241 (also a
story in scope), F-242, F-249 and F-265. The rows also trail other stories
(`public-api.md` lacks eight, `pixel-pipeline.md` lacks F-271 and F-279). The
implementer's note marks this as earlier drift that belongs to the other
owners, but the rule ties the row to whoever edits the file, and this commit
edited all seven. Fix: make each edited file's row match its F-IDs line.

**D3. codecs.md's container detection paragraph has three false sentences.**
Against `detect` and `demux` in `crates/ocelli-codec/src/video/mod.rs:668-736`:
(a) "a program stream or bare PES by the H.222.0 system start codes 0xB9,
0xBA and 0xBB": only 0xBA and 0xBB open a program stream. 0xB9, the
MPEG_program_end_code, is refused as `Malformed`. (b) "and an Annex B
start-code stream otherwise": a 0xB3 sequence header is the bare MPEG-2
elementary stream, `VideoContainer::Mpeg2Es`, for an MPEG-2 codec and
`CodecMismatch` otherwise. Annex B needs `forbidden_zero_bit` 0 and a non-MPEG-2
codec. Anything else is `UnknownContainer`, so "otherwise" is a refusal and
not Annex B. Because the paragraph never names `Mpeg2Es`, "Each container
has its own demuxer" is also wrong for it: Annex B and MPEG-2 ES share
`annexb::demux`. (c) "`sample_data` answers a sample's bytes as a range check
against the input's own length": a transport stream's samples are read from
the reassembled elementary stream and not from the input
(`mod.rs:255-265`).

## Smells

**S1. In codecs.md, "which seek uses" has an ambiguous antecedent, and the closer reading is false.**
"answers `starts_decode` ... as the stream's own fact beside the container's
`stss`, which seek uses." The nearest noun is `stss`. Seek uses
`starts_decode`: `HEAD_STARTS` from `sample.starts_decode` in
`crates/ocelli-wasm/src/video.rs:1064` and `random_access_in` over those
heads. The field's own doc says an `stss` sample that is not an IDR is not a
start point. Say that seek uses `starts_decode` and not `stss`.

**S2. An item from F-246's LLD impact list was left without a ruling.**
The plan names `series-open.md` for "optional display headers and
source/target facts". The commit wrote that content into `viewport.md`
instead, which is a reasonable home. Still, nothing records the departure
from the plan's list, so the implementer's log is the only place that says
so. Record a one-line lead ruling, or note it in the completion ledger, so
step 9's audit does not read it as missed.

## Nitpicks

**N1.** In `pixel-pipeline.md` the table heading is still "The routes, and the two
that are refused". The new `YBR_PARTIAL_420` row is also a refusal on this
stored-sample route, because `accept_source` returns `VideoPlanesRequired`.
Either name it as a third refusal or reword the heading.

**N2.** In `cache.md`, the key sentence "the chosen override window or the active
preset or the file window word, `colour` for a colour image and the file's
window key otherwise" reads as two alternatives where there is one
fallback. `cacheKey` (`page.html` 7637) takes the override, then the preset,
then `colour` for a colour image, and otherwise the file key and series
header.

## Verdicts confirmed

- The added text claims no measured figure. F-270's AC12 medians and F-241's AC24 are not written anywhere, and `benchmarks.md` names neither.
- Spot checks of the "already current" verdicts all hold. F-270 `codecs.md` has the `N_b`, E-8, F.3.3, default-precinct and clamp text. F-277 `cache.md` has the `2 * P` pools of 4 MiB, `pixel-pipeline.md` has `auto_window_frame` and "nothing proportional to the frame", and `benchmarks.md` has `viewer.auto_window_peak`. F-203 `volumes.md` has the five functions and `ResidencyExceeded`, `cache.md` has "held twice", and `feature-availability.md` and `viewport.md` have the `Background::Refuse` and `Background::Mask` rule.
- Checked and true:
  - frame-open's `video_stream`: the refusal order, the single allocation, the (7FE0,0003) UV rule and pad byte, and the empty-equals-absent rule.
  - `photometric_of`'s two routes.
  - pixel-pipeline's 4:2:0 route: the plane formats, the refusals, `VideoMatrix::select` code points, the H.273 normalisation, and `icc` answering `None`.
  - render-graph's CPU raster text, apart from its last GPU paragraph.
  - public-api's video surface and the F-247 boundary correction.
  - overlays.md and build-targets.md on the remote mask route.
  - feature-availability's F-283 numbers: 10 degrees, radius 125, factors 1.5 to 5, the `cut` and `grid` purposes, and the lens refusals.
  - viewport.md's selector, generation, the 8192 by 8192 cap and the three `/preview` headers.
- The Last updated dates are bumped on every edited file, no history section was appended, and every edited file is in the index.
