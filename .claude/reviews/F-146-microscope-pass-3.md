# F-146 review, pass 3

**Reviewed**: Staged tree `40bc945e209bca91359d2071e9aa2ab322a2c0f1`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 2 defects, 0 smells, 0 nitpicks.

The previous five findings were addressed. A SOP without verified tiles
could still choose the wrong tile grid for its level. The channel
inventory also used declarations before checking whether verified frames
were acquired at the shared focus. This could list an unused channel or
suppress a valid multi-channel coarser resolution.

The revised planner anchors each grid on a verified acquisition and
derives channel availability from eligible tile groups. Native fixtures
exercise a displaced grid, unused paths and a multi-channel coarse level.
