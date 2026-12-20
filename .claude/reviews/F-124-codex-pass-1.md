# F-124 independent review, pass 1

**Reviewed**: staged tree `e777e6bc63084ed48a15da062cc86d5461239f6e` against `04a07e07`.
**Reviewer**: Independent Codex reviewer.
**Result**: 4 defects, 0 smells, 0 nitpicks.

1. A retired viewport could leave partly staged warm data under the shared timepoint key. A peer could then construct an incomplete group on its first request.
2. An overlapping paint could supersede the page's acceptance callback after the native worker had committed the timepoint. A refusal of the later paint could leave the page addressing the old residency.
3. Releasing an ordinary hold could cancel a pending temporal member of a different series held by the same viewport.
4. The budget omitted the full native Pixel Data conversion while the original staged body remained live.

The feature also needed equipped evidence for speculative GPU promotion,
per-row table reuse on WebGL2, appearance through time changes and a separate
external fixture receipt. The reviewer ran source and fixture inspection.
