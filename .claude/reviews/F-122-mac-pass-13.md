# F-122 review, pass 13

**Reviewed**: staged tree `41f3084061c49bc0bb64b19f4b050a88c8e4b935`.
**Author / reviewer**: Mac coordinator / independent Mac volume reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks

Only the dedicated Depth range owns its arrow keys. The existing fusion
range and checkbox keep their behavior, and an unrelated range still
permits shortcuts. The incoming broad input selector failed the fusion
regression. Both focused keyboard cases passed after the repair.
