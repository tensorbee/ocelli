# F-122 review, pass 1

**Reviewed**: DeepSeek through OpenCode by Codex, staged tree `7f522cf9b410f4f46d0ef4cf96efc3083b277b25`.
**Result**: 1 defect, 0 smells, 0 nitpicks

D1. In Residency::grow_capacity, doubling is optional headroom. The
algorithm chooses a target without subtracting the retiring atlas and
then refuses the whole growth when that target exceeds available bytes.
A separate Rust caller configured a 2048 limit, one staging cell and
four pinned U16 cells. Admitting one more needs 4 + 5 + 1 cells. Budgets
9 through 12 all refused and 13 admitted. Cap optional growth by the
actual remaining budget, retaining the old charge and all pins. Verify
the exact fit, one cell less, the unchanged old state after refusal and
multiple growths before retirement.

Earlier findings on pinning, reuse, speculative releases, byte accounting
and the release size ceiling were addressed before this pass. The physical
A and B runs drew 100 and 32 bricks. A second scene on B drew 38 of 64,
within the 64-cell hardware limit. The first scene's 32 is its fixture
size. Checked that the separate over-slot proof still requires the exact
first scene count and that both scenes assert the configured byte budget.
