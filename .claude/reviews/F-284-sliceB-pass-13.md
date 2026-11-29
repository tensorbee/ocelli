F-284 slice B pass 13: 0 defects, 0 smells, 1 nitpick.

Confirming pass on slice B fix round 13 (`cd69d140`, `git diff HEAD^ HEAD`) against the lead ruling after slice B review pass 12, S1. The gate is read from `examples/folder-viewer/src/page.html:4430-4525`. Scripts, logs and probe copies are under `scratchpad/review-284-p13/`. Every viewer the probes started was stopped by its own PID.

## What was checked

- `sculptRefused` is gone. `grep` finds no reader left in `examples/`, `packages/` or `docs/`. The only remaining mention is the ruling text in `.claude/plans/F-284-design.md:1393`. Its `blur` and `visibilitychange` listeners are gone. The remaining `visibilitychange` listener at `page.html:2199` and the `blur` at `page.html:4721` belong to playback and the note input and never touched the refused set.
- `sculptRefusedUp` keeps every clear the ruling lists. A fresh press with no sculpt held clears at `page.html:4470`. A cancel clears at `page.html:4480`. A move or over with `buttons` 0 clears at `page.html:4495-4496`. The click that follows the lift clears at `page.html:4500`. Nothing clears it on blur. The pointerup branch at `page.html:4483-4488` refuses without clearing, so the late click stays refused (the pass 10 D1 refusal).
- The hold class reads `sculpt` alone (`page.html:4460-4462`).
- The new comment at `page.html:4518-4525` is true. A blur no longer forgets anything, and clearing on blur would reopen the pass 10 D1 late click.
- The new row at `marks-history.mjs:1923-1950` moves the mouse onto `#tool-length` before the touch sculpt and the refused synthetic press. After the sculpt ends it sends `mouse.down()` and `mouse.up()` with no move.
- Mutation: removing `sculptRefusedUp.delete(id);` from the no-sculpt pointerdown branch (`page.html:4470`) turns marks-history.mjs red at `marks-history.mjs:1948` with "a mouse press and lift on the length tool did not act after the sculpt ended with a refused mouse press that never lifted". `git checkout` of that one file restored it, and `git status` showed a clean tree after.
- The probes were copied unchanged from pass 12. The pass 11 lock probe `probe.mjs` (A to F), `probeG.mjs` (G0 to G8) and `probeH.mjs` (H1 to H7) each give output byte-identical to the pass 12 logs. Every case still holds. The refused pointers stay refused, the class lifts with the sculpt, and a click acts afterwards. In H4 and H7 a real press held across the sculpt's end does not act on its lift, and the click after it acts, blur included.
- These all exit 0: `npx vitest run examples/folder-viewer`, `npm run lint`, `npm run build --workspace packages/core`, `python3 scripts/prose_check.py`, the duplicate scan (empty output), and marks-history.mjs, marks.mjs and conformance.mjs each run alone under `with-timeout.sh 1800`.

## Nitpick

N1. `examples/folder-viewer/src/page.html:4447-4452`. The amended comment says the memory "forgets a pointer at its pointer's lift or cancel". It then says "the up and click layer of the memory survives the pointerup". The code forgets at the click that follows the lift, never at the pointerup itself. Since round 13 there is only one set, so "the up and click layer" names a layer that no longer has a sibling. Line 4452 also runs the pass 10 D2 paragraph onto the end of the same long line. Nobody can see this and no test depends on it. Fix: write "forgets a pointer at the click that follows its lift, or at its cancel", drop "the up and click layer of", and start "The lead ruling after review pass 10, D2" on a new comment line.

## Outside this diff, not counted

`examples/folder-viewer/tests/browser/marks-history.mjs:3094` calls `stopViewer(server)` on the remote refusals viewer. `stopViewer` in `tools/bench/src/viewer_work.mjs:412` takes the child process, and `startViewer` returns `{ child, url, port, pid }`. So `server.exitCode` is `undefined`, the `!== null` guard returns at once, and that viewer is never stopped. Each marks-history run leaves an orphaned `ocelli-folder-viewer` running. This pass's run leaked PID 57283, and this review stopped it. PIDs 10691 and 34067 were started before this pass, also have the f284 worktree as their working directory, and are still running. This review did not start them, so it left them alone. The bug dates from fix round 3 (`68994832`). Fix: `stopViewer(server.child)`, or `stopByPid(server.pid)` as line 3171 does.
