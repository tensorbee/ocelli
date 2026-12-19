# F-122 review, pass 5

**Reviewed**: staged application tree `57b69aa5b0c863a0b95084887528ed7c3fbb7651`.
**Author / reviewer**: DeepSeek through OpenCode / Codex.
**Result**: 1 defect, 0 smells, 0 nitpicks

The previous slot collision is fixed. Commit consumes each assigned
free index once. Rollback leaves the list alone. The new physical
readback checks each of two live bricks after reentry. I also drove
500 sequential moves in each of four banks with capacities 4, 8, 16
and 32. Every step preserved two pinned peers, distinct live indices
and the budget. All 28 residency and 104 focused GPU tests passed.

D1. A pan at constant depth clears the stored movement direction while
preserving the lookahead cells. The next reversal cannot identify them
as stale. With the new browser test applied to the prior implementation,
the physical WebGPU run failed on the reversal. The release counter stayed
at 1 before and after. Preserve direction during movements that leave the
depth and camera axes unchanged and cancel on invalidation even when the
same bricks stay visible.
