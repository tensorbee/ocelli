# F-288 implementation review, pass 5

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 1a9015e8 (F-288, scope the three capture comments to what the check observes). Fix round reviewed as `git diff HEAD~1`, comments only
- `git write-tree`: fe3f01c8a63e2d625f7cf334ce5684255c04c781, the same before and after the pass
- Reviewer: independent, Claude. Implementer: another model.
- No tracked file was edited. `git status --short` shows only the two untracked node_modules trees. Scratch notes in rev-f288e under the session scratchpad, left in place.

## Commands and exits

| Command | Exit |
|---------|------|
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" |
| `npx eslint tools/oracle/src/ecg.mjs tools/oracle/page/ecg.mjs` | 0 |
| `python3 scripts/prose_check.py` | 0, "voice rules clean over 2012 file(s)" |
| `node rev-f288e/timers.mjs` (scratch, a 30 ms timer scheduled inside a try with the page's finally settle) | 0, prints "capture closed -> deferred 30ms" |
| `git diff HEAD~5 -- tools/oracle examples/folder-viewer docs .claude/plans/F-288-design.md`, grepped for defer, settle, lands, belongs, attribut and window on added lines | read every hit |

## Disposition of pass 4

| ID | State | Evidence |
|----|-------|----------|
| D1 | Closed for the three named sentences, open for the same class as D1 and D2 below | tools/oracle/src/ecg.mjs:929 to 934 now says a message emitted before the settle completes lands in its record's window and one deferred longer can land in a later record's window. tools/oracle/src/ecg.mjs:936 to 940 and tools/oracle/page/ecg.mjs:182 to 184 say the same for the page capture. Each is true against the code (the `attributed` slices at ecg.mjs:956 to 957 and the finally settle at page/ecg.mjs:400) and consistent with plan line 301, "A message deferred past a record's settle wait is outside what this check observes". Pass 4's n6 is the case the new sentences now describe |

## Findings

### D1, Defect. The driver comment keeps an unscoped sentence after the scoped one

- tools/oracle/src/ecg.mjs:940 to 942, "renderRow settles its capture shut before returning, so a message deferred during the render is in this record's own capture and in this record's listener window below."
- This is unconditional, and it contradicts the sentence the fix placed in front of it in the same comment. Pass 4's n6 falsifies it: R7's warning deferred 30 ms during the render landed in R9's page capture and R9's listener window, with the run at exit 0. Pass 4's n3 also falsifies the first half: a warning deferred two timer tasks during R7's render was absent from R7's page `console`.
- Smallest repair: delete the sentence, or scope it as "a message deferred during the render and emitted before that settle completes".

### D2, Defect. The page's finally comment claims every render timer fires before the capture closes

- tools/oracle/page/ecg.mjs:395 to 399, "a task the render deferred ... fires while the window is still open, so a message printed after the draw belongs to this record's console ... Timers scheduled during the render run before this resolve."
- `setTimeout(resolve, 0)` only outlasts timers whose delay has elapsed by then. A timer scheduled with a longer delay fires after the capture closes. The scratch timers.mjs reproduces the ordering ("capture closed -> deferred 30ms"), and pass 4's n6 shows the same thing in the page itself. This is a second statement of the claim pass 4 D1 asked to scope, and the coordinator's grep did not reach it. It came in with the story (in `git diff HEAD~5`).
- Smallest repair: scope it as "a zero-delay task the render deferred fires while the window is still open" and drop or scope "Timers scheduled during the render run before this resolve".

### Other hits checked, true

- docs oracle section, "the driver attributes every console and pageerror message its listener collects after the ready window to exactly one record, failing the run otherwise". It does not say the causing record, and the slices partition the array.
- tools/oracle/src/ecg.mjs:992 to 995, the orphan comment. A leftover message is one emitted after the last record's window closed, which is what the slice measures.
- page/ecg.mjs:297 to 298, "nothing printed between render calls is attributed to a record" through the page capture. True, the capture is cleared at entry.
- Plan line 301, AC8. Unchanged by this round and true as pass 4 found.

## Counts

Defects 2, smells 0.

## Verdict

Not clean. Pass 4 D1's three sentences are closed. Two further sentences in the story's diff still claim a deferred message always lands in its own record (D1 and D2 above). Another fix round and pass 6 are needed.
