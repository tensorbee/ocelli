# F-122 review, pass 6

Codex reviewed DeepSeek's OpenCode changes in staged application tree
`6f32c41d0b83d422d1eaaf5c284f296b9aceaa41`.

**Result**: 0 defects, 0 smells, 0 nitpicks

The camera keeps its last depth direction across a pan and invalidates
lookahead when the axes change. The regression case inserts a 0.25 mm
pan before reversing. It failed on the previous WebGPU implementation.
In the release viewer, WebGPU released four cells and WebGL2 released
one. Each prefetched band needed zero mandatory uploads on arrival.
With lookahead disabled, the same moves required four and one.

The allocation change consumes each reused index once per committed
batch. Across 2,000 moves in four cache sizes, two pinned peers stayed
stable and every live key retained a distinct slot within budget. The
physical GPU readback test now returns an error on missing cells and
passed again after that assertion was strengthened.
