# F-138 review, pass 1

**Reviewed tree**: `f1cbbc09b19083bb8376ac813915e639486ff6f7`
**Author / reviewer**: Codex primary and independent Codex reviewer `f138_review`.

## Acceptance challenged

AC2 and AC3, property ownership after moving a window and permission
retirement.

## Defects

1. A failed permission-status query can leave visible facts without any
   subscriber to retire them when the permission changes. Refuse the
   discovery with a named status unless its observer is installed.
2. Changing the secondary screen before moving a viewer does not verify
   that the concrete property observer follows the viewer after it moves.
   Observe the old listener's detach and the new one attaching.

## Smells and nitpicks

None.

## Evidence and limitations

The reviewer traced permission sequencing and the browser proof. Part 14
remains unassessed in the UI. Browser runs are owned by the implementation
wave. Lint separately detected browser globals that required qualification
through `window`.
