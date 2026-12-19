# F-122 review, pass 11

**Reviewed**: staged tree `e91dc6efa2695be7adfe99ce953e48ae8a7a64cb`.
**Author / reviewer**: Mac coordinator / independent Mac graph reviewer.
**Result**: 1 defect, 0 smells, 0 nitpicks

The settle count and registration capacity changes passed inspection.
Removing a row with no speculative keys still settled graph-wide atlas
retirement. An unrelated row close must leave that retirement alone.
