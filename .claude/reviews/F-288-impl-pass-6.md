# F-288 implementation review, pass 6

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 8c2cfaf6 (F-288, delete the two remaining capture claims). Fix round reviewed as `git diff HEAD~1`, comments only
- `git write-tree`: d0ffb90e15f5bfbf66b47f1b3506d93f97e0726c, the same before and after the pass
- Reviewer: independent, Claude. Implementer: another model.
- No tracked file was edited. `git status --short` shows only the two untracked node_modules trees. Scratch notes in rev-f288f under the session scratchpad, left in place (grep-hits.txt holds every hit read).

## Commands and exits

| Command | Exit |
|---------|------|
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" |
| `npx eslint tools/oracle/src/ecg.mjs tools/oracle/page/ecg.mjs` | 0 |
| `python3 scripts/prose_check.py` | 0, "voice rules clean over 2013 file(s)" |
| `git diff HEAD~6 -- tools/oracle examples/folder-viewer docs .claude/plans/F-288-design.md`, added lines grepped for defer, settle, land, belong, attribut, window, late, capture, console, timer, orphan, leftover and pageerror | read every hit |

## Disposition of pass 5

| ID | State | Evidence |
|----|-------|----------|
| D1 | Closed | The unscoped sentence at tools/oracle/src/ecg.mjs:940 to 942 is deleted. The comment at 937 to 940 now says only that a message emitted before renderRow's settle completes is this record's and one deferred past it can land in a later record's capture, which matches the clear at page/ecg.mjs:297 and the finally read after the settle |
| D2 | Closed | The page finally comment at tools/oracle/page/ecg.mjs:395 to 396 now reads "Settle round trip before this capture closes, one zero-delay timer task long." It makes no claim about which render timers fire first, and the code is one `setTimeout(resolve, 0)` awaited before the capture is read |

## Every remaining claim about where a deferred or late message lands

- tools/oracle/src/ecg.mjs:926 to 934, the listener comment. A message deferred past the draw and emitted before the driver's settle completes lands in that record's window, and one deferred longer can land in a later window. True: the window is `consoleMessages.slice(attributed)` taken after the separate settle evaluate, and "can" covers the later case.
- tools/oracle/src/ecg.mjs:937 to 940, the page capture comment. True as in D1 above.
- tools/oracle/src/ecg.mjs:945 to 947, the driver settle. A purpose statement, and the page wrapper only replaces console methods, so it never sees a pageerror.
- tools/oracle/src/ecg.mjs:987 to 990, the orphan comment. A leftover message was emitted after the last record's window closed. True, and the slice is taken after one more settle.
- tools/oracle/page/ecg.mjs:180 to 185, the ready() capture comment. Same scoping as the driver comment, with "can" for the later case. True.
- tools/oracle/page/ecg.mjs:295 to 297, nothing printed between render calls is attributed to a record by the page capture. True, the array is cleared at entry.
- docs/lld/oracle.md:1497 to 1500. The capture is settled shut after the readback and every listener message after the ready window goes to exactly one record or fails the run. True: no await separates the ready slice from the first `attributed` mark, the slices partition the array, and the orphan check fails the run.
- .claude/plans/F-288-design.md AC8 row. Scoped to messages emitted before the record's settle wait, and says one deferred past it is outside what the check observes. True.
- examples/folder-viewer, the guard catalogue and the runbook rows in the range make no claim about console message placement.

## Findings

None.

## Counts

Defects 0, smells 0.

## Verdict

Clean. Pass 5 D1 and D2 are closed, and no sentence the story added still claims a deferred or late message lands anywhere the code does not put it.
