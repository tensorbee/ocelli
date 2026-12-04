# F-247 review, remote shutter acceptance

**Scope.** The `remote-display.mjs` assertions added over `af3958c0`, and the follow-up UID-only change. Production files are unchanged.

**Author and reviewer.** Codex authored the test changes. GLM-5.3-Flash-EXL3 independently reviewed the diff through OpenCode. The coordinator ran the Chromium suite and controlled mutations. GLM reviewed the captured results and did not rerun them.

| Review | Defects | Smells | Nitpicks | Disposition |
| --- | ---: | ---: | ---: | --- |
| Initial coverage | 0 | 1 | 6 | The reviewer verified the fixture attributes and tag order, hand values, publication wait, complementary plain frames and placement in the existing browser suite. The smell concerned out-of-order fixture UIDs and an unexplained gap. |
| Draft follow-up | 0 | 1 | 3 | UID ordering was confirmed. The remaining smell concerned an unrelated terminology change, which was discarded with the comment edits. |
| Final UID-only follow-up | 0 | 0 | 2 | The UIDs are consecutive and declared in the same order as the synthetic instance list. The coordinator searched tracked files for all three involved literals. Only the two new declarations use them. |

The palette assertion drives the actual remote colour display. A rectangular shutter covers the first palette entry and replaces it with display grey 128. The second entry still draws RGB 0, 50, 250. The MONOCHROME1 fixture preserves grey 128 at the covered pixel while the other three pixels change through both invert transitions. The test waits on a visible column before checking the masked one. PS3.3 C.7.6.11 defines the shutter, C.7.9 defines the palette and C.11.2.1.2 defines the LINEAR window.

The coordinator served each isolated mutation through the suite's test HTTP relay. Writing P-Value 0 into the colour shutter made AC22 report RGB 0, 0, 0 instead of 128, 128, 128. Mirroring the inverse shutter P-Value from `0x8000` to `0x7fff` made AC23 report grey 127 instead of 128. Each selected process exited 1 at the named new assertion. The restored normal browser run exited 0. No product worker source was changed.
