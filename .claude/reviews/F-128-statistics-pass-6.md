# F-128 review, pass 6

**Reviewed**: staged tree `cdad40cec92db52f73661f0ee9c04b70cb383b67`.
**Author and reviewer**: Codex authored the feature. The independent
reviewer was `s59_f128_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

The final pass checked the compact response provider field and verified
that it still labels each request independently. Earlier passes exercised
exact arithmetic, Tier B and Tier C fallbacks, late replies and re-posts.

## Evidence

| Pass | Counts, defects / smells / nitpicks | Independent observation and disposition |
|------|-------------------------------------|-----------------------------------------|
| 1 | 3 / 0 / 0 | Reproduced mean and SD rounding differences and an old frame result after A–B–A. The visible ROI test could accept incorrect finite numbers. |
| 2 | 1 / 0 / 0 | Confirmed the signed numerator and SD fallback against 6,000 integral distributions. The hidden and pre-paint source transitions still admitted an old request. |
| 3 | 1 / 0 / 0 | Visible and hidden selection races retired correctly. A second frame reusing the first frame's pending file re-post retained the wrong token. |
| 4 | 0 / 0 / 0 | The replacement-ID regression passed. Independently checked visible, hidden and pending-preview transitions, source clear, active 410 retry and pagehide. |
| 5 | 0 / 0 / 0 | HTTP provider header and JSON separation reviewed after compatibility fixes. All 80 focused video and histogram checks passed. |
| 6 | 0 / 0 / 0 | Isolated Rust check confirmed the optional compact enum takes one byte, request ownership is separate and labels remain cpu and gpu. The staged diff passed its whitespace check. |

## Defects

No open defects. Use a single division after summing the exact signed
integral values. Preserve the CPU accumulation order near a display SD
tie. Recompute the binding after the file post, under the original
selection generation. Assert literal modality values and counts in the
release workflow.

## Smells

None open.

## Nitpicks

None open.

## Verified clean

The provider header describes the successful result used by the caller,
including CPU fallback after GPU intermediate work. Arithmetic, visible
results and source ownership have independent controls.

## Limitations and handoff

The physical GPU and equipped Chromium runs were author verification.
The final independent pass did not rerun the full suite.
