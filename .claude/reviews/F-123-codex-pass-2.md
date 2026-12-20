# F-123 chunk-cost review, pass 2

**Reviewed**: staged tree `3e25966a49bef971dd9c1ea00aa36d9d68656b80` against `d0ce81c3`.
**Reviewer**: Independent Codex reviewer.
**Result**: 2 defects, 0 smells, 0 nitpicks.

1. Apply rechecked cached dimensions. A panel could reflow during the
   same task and send the proposal before `ResizeObserver` marked the
   new extent.
2. The worker bridge covered pending and unavailable replies in a mock.
   The actual View controls still needed to show no price and disable
   Apply for those replies, and the native incomplete-volume condition
   needed a fixture.

The review verified the non-zoom camera guard, observers for outgoing
rays and physical GPU work, the More capability row and empty input
handling. The equipped capacity and mutation runs were pending.
