# F-288 implementation review, pass 4

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 354ed18d (F-288, AC8 checks the listener capture and the capture sentences are scoped). Fix round reviewed as `git diff HEAD~1`
- `git write-tree`: 8c7fa7bd1d3431b8a13ea8613d076c60b537bdc0, the same before and after the pass
- Reviewer: independent, Claude. Implementer: another model.
- End state: `git diff --quiet HEAD` exit 0, `git status --short` shows only the two untracked node_modules trees. Each page mutation was applied to tools/oracle/page/ecg.mjs from a scratch backup, page/dist rebuilt with `npm run build:page`, the driver run, the backup copied back, `cmp` clean, page/dist rebuilt again. tools/oracle/node_modules was left as the real copy and not staged. The clean driver was rerun green last.

## Commands and exits

| Command | Exit |
|---------|------|
| `npm run build:page` in tools/oracle | 0 (before, between and after every mutation) |
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" (run first and again last) |
| `npx eslint tools/oracle/src/ecg.mjs` | 0 |
| `bin/ocelli.sh gate guards` | 0, ALL GREEN |
| `bin/ocelli.sh gate prose` | 0, ALL GREEN |

## Disposition of pass 3

| ID | State | Evidence |
|----|-------|----------|
| D1 | Closed for the plan, open in the code comments as D1 below | Plan line 301 now scopes the page capture to "emitted before the record's settle wait completes", the listener to messages "before the last record's settle wait completes", and adds "A message deferred past a record's settle wait is outside what this check observes". Each is true against the code: the windows are `attributed` slices taken after the driver's settle evaluate (tools/oracle/src/ecg.mjs:950 to 956), the orphan slice follows one more settle (ecg.mjs:995 to 999), and n6 and n7 below show a message past the settle wait fails nothing. "Exactly one record" holds by construction because consecutive slices partition the array |
| S1 | Closed | ecg.mjs:699 to 700 now requires `entry.console` and `entry.listenerConsole` both empty, and the detail carries `listenerConsole`. n2 and n3 now go red on AC8 |

## Mutation table

| ID | Mutation | Expected | Actual |
|----|----------|----------|--------|
| n2 | page, R7 `setTimeout(() => { throw new Error("late R7 throw") }, 0)` at the top of renderRow's finally | red on AC8 | red, exit 1, AC8 detail `console: []`, `listenerConsole: [{"type":"pageerror","text":"late R7 throw"}]` |
| n3 | page, R7 warning deferred two timer tasks at the same place | red on AC8 | red, exit 1, AC8 detail `console: []`, `listenerConsole: [{"type":"warning","text":"late R7 warning two tasks"}]` |
| n6 | page, R7 warning at 30 ms | green, the plan's new sentence says it is outside what the check observes | green, exit 0. The warning sits in R9's page `console` and R9's `listenerConsole`. The plan sentence is true. The code comments in D1 are not |
| n7 | page, R6 warning at 30 ms | green, same sentence | green, exit 0, the warning in R8's `listenerConsole` only |

## Findings

### D1, Defect. Three code comments still claim the attribution the plan was scoped away from

- tools/oracle/src/ecg.mjs:929 to 931, "closes after a settle round trip, so a message deferred past the draw still lands in the window of the record that caused it".
- tools/oracle/src/ecg.mjs:935 to 938, "so a message delivered after one record's evaluate resolved can never land in the next record's window".
- tools/oracle/page/ecg.mjs:182 to 183, "because a message the browser delivers after one record's evaluate resolved belongs to no later record's window".
- Mutation n6 falsifies all three. R7's warning at 30 ms was delivered after R7's evaluate resolved and landed in R9's page capture and R9's listener window, a later record and not the one that caused it, with the run at exit 0. These are pass 3 D1's overclaim, which the fix scoped in the plan's AC8 row and left in the source that the row describes. All three were written by this story (89fd6df7 and 397a8af9).
- Smallest regression: scope each comment the way plan line 301 now reads. A message emitted before the record's settle wait completes is this record's. A later one lands in whichever window it arrives in, or in the orphan check, or is not collected.

## Counts

F-288 pass 4: 1 defect, 0 smells, 0 nitpicks.

## Verdict

Not clean. Pass 3 S1 is closed: AC8 now reads the listener channel and n2 and n3 go red on it. Pass 3 D1 is closed in the plan, whose rewritten sentences, including the new one about what the check does not observe, are true against the code and against n6 and n7. The same overclaim survives in three source comments written by this story, which n6 falsifies.
