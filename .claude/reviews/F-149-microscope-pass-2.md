# F-149 review, pass 2

**Reviewed**: Staged tree `d0554ee9a1c87ceb0aab25157aef09f70a0d2783`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

The five earlier findings are fixed. During resize or a mixed Compare
move, a delayed slide redraw allows the canvas to stretch with the old
pixels while the ANN overlay uses the old dimensions. Retire the overlay
and the active request target until the replacement publication matches
the current extent.
