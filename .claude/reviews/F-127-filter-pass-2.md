# F-127 review, pass 2

**Reviewed** index `4da99ecb03c01583a10064ffe1ccaa423c6f2edb` against
`094e6ba143097e3a9e5877892cef8d56f56cfef5`. No unstaged changes before
the report. This report is outside that index.

**Author / reviewer** Codex lead / review2. I wrote no implementation.

**Result** 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 and AC2 cover vertical Sobel and half-up blending on a narrow source.
AC5 to AC8 cover a changed source during a local trial, a remote image
taking over four different local states and refusal after a settled draw.
The local and remote probes extracted the actual pinned page functions
with TypeScript and used synthetic state and stub DOM elements in Node.

## Evidence

Darwin arm64, Node 24.13.0 and rustc 1.97.1.

| Command and selection | Input | When | Exit and observation |
|---|---|---|---|
| git diff --cached --exit-code against supplied tree, git diff --exit-code and git diff --cached --check | Index above | Now | 0 each |
| rustc --edition 2024 --test, separate temporary executables | Staged Filter, validate and filter_cpu with module imports and error derives adapted for standalone compilation, all three CPU fixture tests plus one independent test | Now | Original 0, blend numerator 50 changed to 49 gave 101 with 0 in place of 1, restored 0 |
| node --input-type=module, setCpuFilter, setCpuInterpolation and publishCpuCanvas | Existing boundary-wasm SHA256 `980408e4ea23e64a01f5a51d9248d44072363e5a91ae248566651389dea1b58a`, one stored 40, Node ImageData and 2D context sink | Now | 0, refused ten invalid codes and incompatible interpolation, kept the published byte, recovered |
| npx vitest run examples/folder-viewer/src/page-seg-edit.test.ts | Shared segmentation, applied presentation and adjacent tests | Now | 0, six passed |
| node --test examples/folder-viewer/tests/browser/filter-case-receipts.test.mjs | Named filter receipt | Now | 0, one passed |
| node --input-type=module, remote activation VM | showRemoteFrame, remotePrepareActivation, retireSignal, syncFilter and filterReason | Now | 0, D1 reproduced |
| node --input-type=module, changed source VM | pumpMain, fetchGrey, requestGrey, postPreview, ensureFile, changedError, showFault and syncFilter | Now | Initial harness missed segEditJob and exited 1. With no pending edit, 0 and D2 reproduced |
| Author scratch, physical Metal and release viewer scripts | Earlier implementation | Prior | Author reported 0. I did not rerun device or browser jobs |

## Defects

### D1, hidden local layout blocks a displayed remote image

At `examples/folder-viewer/src/page.html:9763,9791` eligibility and
control state test local tile and waveform flags before considering the
remote owner. Activate a remote monochrome stack with known absence of
padding over four local tiles or a settled local waveform. The viewer
preserves these flags for Show local. The remote canvas owns the cell
but the picker is disabled with a single-image requirement. Over Linear
and Smooth the same remote owner correctly offered Off and enabled the
picker. The waveform flag also suppresses the remote corner at line
11854. This violates AC8 for a single remote stack. Test all four
handoffs, apply a filter and return to the preserved local layout.
Consider local flags only on a local owner and retain the MPR exclusion.

### D2, filter rollback keeps a changed file on screen

At `examples/folder-viewer/src/page.html:9645` the rollback consumes
FileChanged when the desired filter differs from the painted filter.
Start Smooth on an unfiltered slice and let a probe mark the file
changed. The restarted pump gets FileChanged from ensureFile at 6584.
With a pending choice of 612 the VM retained paintedImage and the
visible stage, left the fault hidden and wrote only the sidebar notice.
With choice 0 it cleared paintedImage, hid the stage and showed the
changed-file fault. AC6 requires source ownership to survive late
requests and `tests/browser/changed.mjs:192` requires that fault.
Give source retirement precedence over filter rollback. Cover a pending
activation and pending Off during file change, then reopen the source.

## Smells

None.

## Nitpicks

None.

## Verified clean

Pass 1 D1 now rejected NaN, infinity, overflow, negative, fractional,
string, null, undefined and invalid numeric selections. The settled
Gradient stayed black with no extra writes. Gradient at half strength
drew 128, Off drew 255, and Nearest after a Linear refusal drew black
again. Pass 1 D2 and D4 have guards in the shared history and presentation
paths and passed the page tests. Pass 1 D3's original Linear and filtered
activation cases now start remote Off. D1 above is the adjacent layout case.

The [PS3.3 C.11.2 LINEAR rule](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html)
gives identity at 128/256 on byte inputs. The independent Smooth test
on one row of 0,64,128,255 gave 4,64,132,247 at half strength. For
three constant rows of 0,40,255 the vertical Sobel centre at 75 percent
gave 201. The WGSL signs disappear in the absolute magnitudes and the
blend clips before mixing. The guide descriptions name display filtering
and independent source measurements. The browser evidence is scoped to CPU.

## Limitations and handoff

The Node sinks exercise the actual generated exports and page functions
without physical browser presentation. The author owns equipped reruns,
the two repairs, final staging and a fresh independent pass. No sprint
verification or closure claim.
