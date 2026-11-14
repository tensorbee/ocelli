# F-280 design review, pass 2

**Reviewed**: coordinator repair, SHA-256
`5a51dbb0bccad88b7022a4e08d568595ecce78cb91b2739adac3b6573273cf21`.
**Reviewer**: separate Codex reviewer, independent of the coordinator repair.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded repair review.

## Original findings

Pass 1 D1 is resolved. The new lastDrawableColour state is null at viewport
creation and series replacement, is updated only by a drawable destination,
and is retained through an unreadable slice. The color-kind reset compares
that retained kind and the preset-offered clear likewise runs only on a
drawable destination. Ordinary undrawable scrolling bumps the choice epoch
without clearing the window. Reset alone explicitly clears it there.
Color to unreadable to color and monochrome to unreadable to monochrome
are separate same-kind controls. Monochrome to unreadable to color tests
the genuine kind transition. Reset on the unreadable image is independent.
The new field belongs to the census and viewport reset pins.

Pass 1 D2 is resolved. The HLD performance paragraph now acknowledges an
extra preview on an inverted Reset cache miss, consistent with the retained
Compatibility and Performance descriptions.

Pass 1 D3 is resolved. AC7 explicitly says GREEN on both sources and pins
the latest-reader-choice behavior. It no longer supplies false old-source
RED evidence.

The three nitpicks are also resolved. The round 3 amendment and Markdown
spans are present. The earlier D4 list includes the F-205 propagation pin
and Scope points to the complete AC18 inventory. The replacement linked
control now names heldResetDistinctWindows with LINEAR centre 40 width 400
and SIGMOID centre 100 width 300 slices. Its discriminating observation is
the target's copied pair and function after held Reset and ArrowDown, with
cache explicitly dropped.

## Adjacent paths and evidence boundary

Read actual showIndex and resetView on product HEAD
`0f6e455843abd6e35ed82b0da1fd1242adba009a`. The current earlier color-kind
clear and preset-offered clear explain why guarding only the later unreadable
branch was insufficient. The repaired retained-kind rule covers both of
those earlier consumers. Epoch invalidation still rejects an older local
trial across an unreadable destination, and the eventual genuine drawable
kind transition still clears and invalidates it. This review traced those
states without executing browser controls.

Rechecked the remote scope, ownership, approach and AC19. Commit remains
at command dispatch. The pending batch carries its choice epoch and is
rechecked at frame flush after a newer choice on the same viewport. There
is no invented receipt or acknowledgement and remote commit performs no
local showIndex or commitLabels draw. Actual flush instrumentation must be
adapted to F-202's landed code and executed before acceptance.

No new operator question was found. This confirms the listed design repairs,
not completed feature acceptance or every historical cross-reference in the
full plan. Read-only inspections exited 0. No browser, GPU, mutation,
product test or verification profile ran. No patient data, corpus data or
F-273 plan was opened. No plan/product edit, staging or commit occurred.
