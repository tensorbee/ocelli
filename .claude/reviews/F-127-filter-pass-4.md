# F-127 review, pass 4

**Reviewed** staged tree `dc4cf19303a0ed0501cadedda5b26ce8f94a3082`
against `094e6ba143097e3a9e5877892cef8d56f56cfef5`. No unstaged paths
or untracked files before writing this report. The report is outside
the reviewed tree.

**Author / reviewer** Codex lead / review4. I wrote no implementation.

**Result** 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 to AC3 cover median rank, padding substitution, partial strength,
unclipped sharpening and saturated Sobel response. For a second median
check I used only 13 and 218, which are display bytes under the
PS3.3 C.11.2 LINEAR window at 128/256. A majority count determines
the median without sorting. I varied every bit pattern of nine samples,
each possible exclusion position and each of the four strengths. The
excluded sample casts the centre's vote and retains its original byte.

AC5 to AC8 cover ownership, refusal and recovery. A single stored 40
at LINEAR 40/1 produces white. Gradient of a constant produces zero.
Half strength yields 128. I tried malformed inputs and incompatible
interpolation in both directions, then returned to Gradient.

## Evidence

Darwin arm64, rustc 1.97.1, Node 24.13.0 and Vitest 4.1.12.

| Command and selection | Input | When | Exit and observation |
|---|---|---|---|
| git diff --cached --quiet against supplied tree, git diff --quiet and git diff --cached --check | Review index | Now | 0 each before and after checks |
| npx vitest run examples/folder-viewer/src/{page-remote,page-video,page-seg-edit}.test.ts | Pinned page and current owner fixture | Now | 0, 303 passed |
| rustc --edition 2024 --test, isolated executables | Staged Filter, validate and filter_cpu with error attributes removed and imports adapted, all four staged CPU fixtures | Now | 0 original, 101 for each adjacent rank mutation, 0 restored |
| Same standalone test with independent majority check | 512 patterns times nine positions times four strengths | Now | 0, all 18,432 combinations passed |
| node --input-type=module using setCpuFilter, setCpuInterpolation and publishCpuCanvas | Existing boundary-wasm SHA256 980408e4ea23e64a01f5a51d9248d44072363e5a91ae248566651389dea1b58a, Node ImageData and 2D sink | Now | 0, six writes with grey levels 255, 0, 128, 255, 255, 0 |
| node --test examples/folder-viewer/tests/browser/filter-case-receipts.test.mjs | Route, run, frame and failure checks | Now | 0, one passed |
| Metal and release browser suites | Author handoff, metal2.log and viewer3.log | Prior | Author reports exit 0, separate runs |

## Defects

None found in this pass.

## Smells

None.

## Nitpicks

None.

## Verified clean

Pass 3 D1 closes with a remote image owner in the corner fixture.
The existing visibility and text assertions remain. The retained tile
and ECG cases also passed, including padding refusal and recovery.

Pass 3 D2 closes on the new asymmetric grid. Sorted indices three
and five gave blended centre levels 88 and 103. The fixture requires
95. The device test now checks the same grid. The other added cases
check an unclipped 112 and two simultaneous Sobel responses of 765,
which require saturation. The shader selects the fifth smallest value
and clamps the filtered level before blending.

Pass 1's malformed numbers no longer changed the drawn frame. Neither
the invalid setter calls nor an identical repeat added a canvas write.
The shared working segmentation and applied presentation guards passed
their focused tests. I traced the changed-file branch to the viewport
fault path ahead of any reuse of stale pixels. README, Use and More
describe the supported monochrome scope and remote padding restriction.
The two catalogue cases claim CPU observations only.

## Limitations and handoff

I used the existing generated module with a synthetic canvas sink.
I did not rebuild Wasm, exercise hardware, drive a browser or run corpus
and comparison gates. The author owns verification of the final staged
tree including this report and subsequent completion edits.
