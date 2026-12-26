# F-147 review, pass 2

**Reviewed**: Working source and standing receipt changes based on `0266b920`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 4 defects, 0 smells, 0 nitpicks.

1. The browser checked that the local series still existed but could apply
   returned local placements that differed from the requested binding.
2. A canceled draw could restore a blank series key before releasing
   staged volume residency.
3. A refused first draw could erase the previous stack's appearance.
4. Mixed Compare could appear enabled if the eligible volume was outside
   the first cell, while the entry operation required the first cell.

The generic unknown frame, current focus after a delayed request,
same-size slide retirement, and standing receipt registration were
rechecked. The review was read-only.
