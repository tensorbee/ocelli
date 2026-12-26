# F-148 review, pass 1

**Reviewed**: Working implementation based on `38906d8b`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 9 defects, 0 smells, 0 nitpicks.

1. The equipped preflight expected the old served-asset count.
2. Showing a counterpart did not focus the destination.
3. A projection could save before the destination accepted the point.
4. A projected point beyond the acquired slice extent could appear on its edge.
5. Repeating a pair could duplicate it, and reloading an identical registration retired existing points.
6. Dot-product inversion could drift when admitted slide direction cosines are rounded.
7. A volume worker trap could strand the point query or leave a retired marker visible.
8. The native slide observation lacked the rendered SOP and frame identity.
9. The browser test observed closing the mixed scene, but needed selected-point changes, slide movement, source retry, and incomplete manual pairing.

The review was read-only. The main run owns browser, GPU, and fixture proof.
