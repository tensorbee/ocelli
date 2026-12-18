# F-122 review, pass 2

**Reviewed**: DeepSeek through OpenCode by Codex, staged tree `82a0d3fb6bc3db3175b0adbbd665616a9fe1aece`.
**Result**: 1 defect, 0 smells, 0 nitpicks

The pass 1 case now admits exactly at 10 cells. The independent caller
confirmed all four budgets 10 to 13 admitted and 9 refused. The tests
also cover delayed release of the old charge across two growths.

D1. An initial five-key union in a 256-cube U16 bank fails with a
seven-cell budget even though a 1 by 2 by 3 grid plus the staging cell
fits. Reproduced with budgets six through ten. Five cells cannot be
packed exactly when each axis is limited to four. The ideal growth
target needs to round up when available bytes can pay for the smallest
legal grid. Verify all products against an independent enumeration.
