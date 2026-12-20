# F-127 review, pass 1

**Reviewed** staged tree `3532fe940c40ea58cf2878e1f234e29ba228cbae`
against `094e6ba143097e3a9e5877892cef8d56f56cfef5`. No unstaged changes.
This report is outside that tree.

**Author / reviewer** Codex lead / review1. I wrote no implementation.

**Result** 4 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 and AC2 challenge the Sobel divisor with an isolated 160.
AC5 to AC8 challenge ownership across a working segmentation shared by
two cells, a remote takeover of a disabled local control, an applied
grayscale presentation state and an invalid direct Wasm setter call.

## Evidence

Darwin arm64, rustc 1.97.1, Node 24.13.0. The VM probes used staged
page functions extracted from the pinned tree and synthetic objects.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| git diff --cached against the supplied tree, git diff --name-only | Review index | Now | 0, no differences |
| rustc --edition 2024 --test, separate temporary executables | Staged Filter, CPU validate and filter_cpu, all three compute filter fixtures. Stripped thiserror metadata and replaced module imports for standalone compilation | Now | Original 0, divisor 4 changed to 5 gave 101 with 64 instead of 80, restored 0 |
| node --input-type=module, real setCpuFilter and publishCpuCanvas | Existing boundary-wasm module SHA256 11e87a6f6b86a9b1c1cbdc1ca5ae93c3a1a14c92d547f58a4e35efb8c2e35057, one stored 40, Node ImageData and 2D context sink | Now | 0, malformed inputs changed published bytes in D1 |
| node --input-type=module, VM redrawSegSession and requestGrey | Two cell records, one shared working revision, intercepted postPreview headers | Now | 0, D2 reproduced before HTTP |
| node --input-type=module, VM remoteSettleReply, showRemoteFrame, syncFilter, filterReason and presentationOwner | Local Linear, then remote Nearest, then a local presentation. Stubbed unrelated UI and simulated activation resetting interpolation | Now | 0, D3 stale disabled control and D4 simultaneous ownership |
| node --test examples/folder-viewer/tests/browser/filter-case-receipts.test.mjs | Named evidence, invalid route, run, frame and exit | Now | 0, one passed |
| Metal, native HTTP, local browser, remote probe | Author scratch handoff, separate builds | Prior | Author reports passes, no independent equipped rerun here |

## Defects

### D1, invalid numbers select a valid filter at the Wasm boundary

`crates/ocelli-wasm/src/canvas.rs:2718` accepts a u32. WebAssembly
converts the JavaScript number before Rust validation. Following 255
unfiltered and 0 for Gradient 1124, code 257 correctly refused, but NaN
restored 255, 1124.5 drew 0, and 4294967296 restored 255. Code 0 still
worked after a valid Gradient. The page worker checks integers, but
direct callers of the generated API bypass that check. AC8 and the
approved boundary contract require invalid values to preserve state.
Validate the number before narrowing and extend the actual canvas test
with those invalid codes followed by Off.

### D2, a working segmentation can blank another cell

`examples/folder-viewer/src/page.html:6114,7663,7743,10643` combine
series-wide overlay visibility with cell-local filter eligibility. The
VM admitted Smooth on cell 1 and editing in cell 0. When revision 1
became visible, cell 1 sent both X-Ocelli-Seg-Edit 1 and X-Ocelli-Filter
smooth:100. `serve.rs:6157` rejects that combination. The filter already
matches the painted code, so the pump at page.html:9630 falls through to
showFault and hides the image. This violates AC6 and AC7. Test a second
filtered cell of the same series across an edit, visibility toggle and
history replay. Resolve the conflict by name before issuing the request.

### D3, remote activation inherits local filter controls

`examples/folder-viewer/src/page.html:5393,5456` skips control sync
for a new owner whose displayFilter is undefined. The check also precedes
installation of the owner. The VM activated a remote image with confirmed
absence of padding over local Linear. The owner was eligible but the
picker stayed disabled with the local Nearest requirement. AC8 needs an
accessible remote action. Sync after ownership and interpolation commit.
Exercise a previously disabled local cell and a previously filtered
one through Display and Show local.

### D4, an applied presentation hides the filtered image

`examples/folder-viewer/src/page.html:9748,16801,16986` admits filtering
and retains an applied presentation for the same image concurrently.
The VM returned true for presentationOwner and an empty filter refusal.
The opaque overlay at line 346 draws its own canvas above the base. Only
the hidden base changes when the filter is applied. AC5 and AC7 require
visible output or a named refusal. Test both orders of application and
clearing the presentation. Refresh controls at each transition.

## Smells

None.

## Nitpicks

None.

## Verified clean

The impulse fixtures discriminate the Sobel scale. The CPU and WGSL
expressions use centre substitution, saturate sharpen before blending
and preserve excluded centres. The GPU path borrows the renderer and
uses the existing scratch slots without adding a queue submission.
The preview request validates the returned header before adoption.
README, Use and More describe CPU stack filtering with a remote padding
restriction. More leaves the GPU viewer tiers unmeasured.

## Limitations and handoff

These are bounded arithmetic, API and page composition checks. I did
not run a physical browser, GPU or corpus, or rebuild the Wasm module.
The segmented response and presentation stacking consequences were
traced in source. The author should add permanent regressions through
the affected consumers and request a fresh independent review.
