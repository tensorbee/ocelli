# F-284 slice A1 review, pass 4

**Reviewed**: HEAD 64da02bd (fix round 3) on work/f-284-glm-s49, the fix as `git diff HEAD~1`. Worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f284. `git write-tree` 0dde472260275dfff6f1978d319f8d661bb0128b before and after the review, before this record was written. Untracked: the node_modules symlink only.
**Author / reviewer**: implementer is GLM. Reviewer is Claude Opus 5.5 as an independent subagent that wrote none of the code. Pass 3 was read whole.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Commands and exits

| Command | Source | Exit and observation |
|---------|--------|----------------------|
| `npx vitest run` in scratch `rev-f284d/copy` | a copy of the HEAD store, its test and `sr.ts`, node_modules symlinked | unmutated 16 of 16 green, M20 2 of 16 red, restored copy `cmp` identical and 16 of 16 green |
| `npx vitest run packages/core` | HEAD | 0, 1223 tests |
| `npx tsc --build` | HEAD | 0 |
| `npx eslint packages/core/src` | HEAD | 0 |
| `python3 scripts/prose_check.py` | HEAD | 0, voice rules clean over 2017 files |
| `git status --porcelain` at the end | worktree | node_modules only |

The worktree was never mutated. Mutants ran only on the scratch copy.

## Disposition of pass 3

| Finding | Status | Evidence |
|---------|--------|----------|
| D6 trim branch of the history cap never asserted frozen | closed | `expectFrozenState` now runs after the 51st put and on `walked`, `restored`, `undoneBloated` and `redoneBloated`. M20 is red in both cap cases. The fix diff touches only `annotation-state.test.ts` and adds the pass 3 record, so it is test-only |

## Mutation table

| ID | Mutation (annotation-state.ts) | Result | Tests that went red |
|----|--------------------------------|--------|---------------------|
| M20 | `capSteps` returns `steps.slice(...)` without `freezeSteps` | red | "caps the history at 50 entries and drops the oldest" at test line 526 (put route), "caps the stacks that undo and redo grow" at line 564 (undo trimming redo) |
| M20b | M20 with the line 564 assertion deleted from the test copy | red | same two cases, the second now at line 572 (redo trimming undo) |

M20b shows each of the three trim routes, put, undo and redo, is caught on its own rather than only through the first assertion reached.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- `records: Object.freeze([])` in the bloated redo fixture is needed for `expectFrozenState` to judge the store rather than the fixture, and the records list is passed through untouched by undo, so it does not mask a store defect.
- The two `expect(...).not.toBeNull()` lines precede each `as AnnotationState` cast, so a null result fails rather than passing through the cast.
- `walked` and `restored` do not reach the trim branch, since neither stack exceeds 50 on those routes. Their assertions are harmless extra coverage and the trim branch is covered by lines 526, 564 and 572.
- No runtime line of the store changed, so M1 to M19 and M21 to M26 from passes 1 to 3 stand on unchanged code and were not re-run.

## Limitations and handoff

- Browser halves of AC3 to AC6 are still not exercised, as in passes 1 to 3, because no page wiring exists in this slice.
- Next owner: lead, slice A1 review loop is clean.

**Counts**: F-284 slice A1 pass 4, 0 defects, 0 smells, 0 nitpicks. Verdict: clean.
