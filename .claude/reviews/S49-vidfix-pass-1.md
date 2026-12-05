# S49 video teardown review, pass 1

**Reviewed** Video controller blob 425d034cbaa4028c66ce44f5d105037dd807f77e and unit test blob dda21562c2b8ebe61cbfe4732400aaefc5bbd05f over f9b238e2.

**Author and reviewer** Codex implementer vidfix_implementer and Codex coordinator.

**Result** 0 defects, 0 smells, 0 nitpicks in the repair.

## Acceptance challenged

The existing browser test reproduced the baseline timeout at `twoCellsAndLateCopy`, where sample 48 must retarget the worker still holding sample 47's copy. The visible request follows the aborted turn's microtasks now that the viewer defers its neighbour prefetch.

The aborted turn schedules idle teardown for the next task. The callback verifies the cell is idle, its worker is the same, and no newer native issue was made. An active replacement owns its own cleanup. A completed replacement has a newer issue. Explicit release and forget still destroy their workers immediately.

## Evidence

The implementer's 37 focused tests passed. The issue guard, active-turn guard and idle cleanup mutations each failed the corresponding regression assertion. The independent probe exercised an explicit release before the deferred callback, followed by a fresh worker. It passed and failed by sending an extra native release when the callback guard was removed. The probe used synthetic tuples and no browser.

The tracked page and browser suite are unchanged. The existing browser test on the rebuilt controller supplies the same-worker acknowledgement and late-copy publication check.
