S49 window diagnostics pass 1: 0 defects, 0 smells, 3 nitpicks.

Commit 1e2391e3, examples/folder-viewer/tests/browser/window.mjs only.

## Driven

- Mutation: `observeRegionGestureOwnership` hold tuple forced to `frame: 7` (line 1195), restored with `git checkout` of window.mjs. Exit 1 with
  `Error: pendingRegion: exact held request admission timed out for {"path":"/preview","file":"...2","frame":7,"plain":true,"preset":"","windowIndex":""}, saw [{"method":"POST","x-ocelli-file":"...2","x-ocelli-frame":"0"}, two neighbours]`.
  The case, the tuple and every request on the path with its method and x-ocelli-* headers are named. The original error survives as `cause` with its own stack, and `console.error` in `main` prints both.
- window.mjs run 1 (load 9.95): exit 1, the real flake, now named:
  `publishingRegion: exact held request admission timed out for {"path":"/preview","file":"...150.2","frame":0,"plain":true,...}, saw [{"x-ocelli-file":"...150.0","x-ocelli-frame":"0"},{"x-ocelli-file":"...150.3","x-ocelli-frame":"0"}]`.
- window.mjs run 2 (load 9.77): exit 0.
- npm run lint 0, npx tsc --build --force 0, prose_check 0. No target/ at the worktree root, no viewer left running.

## Checked, no finding

- Deadline start: the timer is armed only after `await page.route` resolves and only when `entries.length === 0`. A handler that admits before the timer exists pushes the entry and resolves the promise synchronously in the same turn, so the guard skips the timer and the hold stays resolved. No await sits between the route resolving and the guard, so no admission can slip between them. `admit` clears a timer that exists, `cancelAdmission` on a settled promise is a no-op as before. The value is still 8000 ms, and the terminal deadline is unchanged.
- Matching: `heldRequestMatches` and the `released` check are untouched, recording runs before them and does not return or continue the route, so every hold matches exactly as before. Importers (corners.mjs, colour.mjs, auto.mjs, preferences.mjs, overlays.mjs) only await `admitted` or wrap its message, so they see the same promise semantics with a longer message.
- Runner: all 29 `alone` calls in `main` pass a name matching the variable they assign. The wrapper rethrows on every path, so no failure is swallowed.

## Nitpicks

1. The admission timer repeats the literal 8000 instead of sharing `deadline`'s default, so changing one leaves the other behind.
2. `saw` keeps growing after admission and after release for the hold's life, which only the timeout ever reads. Harmless, but the `/inspect` all-hold in `observeTiles` records every inspect for nothing.
3. `alone` prefixes `error.message`, so a thrown non-Error reads `name: undefined` (the cause still prints), and a `startViewer` failure sits outside the `try` and carries no case name.

## For the lead, outside this diff

The flake reproduced in a standalone run, not only under the full gate, and in `publishingRegion` rather than the case the brief named. The record says the ct-1 POST for file .2 never reached the route at all, while its neighbours .0 and .3 did. So the matching request was not sent with other headers, it was not sent through the route. Most likely the frame was answered by something that started before the hold, such as an in-flight prefetch landing after `dropCache`. That cause sits in `observeRegionGestureOwnership` or the viewer and needs its own story.
