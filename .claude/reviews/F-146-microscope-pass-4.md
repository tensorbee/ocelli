# F-146 review, pass 4

**Reviewed**: Staged tree `cd02082a32ee824aed03c0693f4533d19c297ac1`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

The pass confirmed that unacquired optical path declarations and
unverified frame positions no longer mask usable channels. It found a
separate case where one valid optical path on its own grid still took
precedence over two compatible paths on another grid.

The next tree selects the grid with the most distinct verified paths at
the shared focus. A fixture exercises the two compatible channels with
the valid outlier and checks that the outlier is disclosed.
