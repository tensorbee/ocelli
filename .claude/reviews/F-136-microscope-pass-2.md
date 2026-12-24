# F-136 review, pass 2

**Reviewed tree**: `0aa49f4d75edc7e1b243066fa2e9f93dfae58223`
**Author / reviewer**: Codex primary and independent Codex reviewer `f136_review`.

## Acceptance challenged

AC2 and AC6 through differing synthetic pixels and a selected-file failure.
AC3 through restored window bounds and the reuse of an open window.

## Evidence

The virtual and physical Chromium logs passed. The reviewer independently
reproduced an open window moved within its target display after a save.
Confirmed the earlier missing-frame fallback and stale-pixel defects were
resolved by the staged implementation and new probes.

## Defects

### D1, Restore bypasses differing bounds when the window is still open

The browser focused a same-display existing window whose current bounds
differed from the saved rectangle. Exercise Restore while the moved window
is still open. Apply the saved rectangle or make the refusal actionable.

## Smells

None.

## Nitpicks

None.

## Limitations and handoff

The reviewer reproduced the shortcut against pinned source in memory and
did not launch a browser. The next pass reviews the live-window refusal
and its regression, and rechecks the closed-window restore remains valid.
