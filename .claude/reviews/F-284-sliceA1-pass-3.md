# F-284 slice A1 review, pass 3

**Reviewed**: HEAD acdb04be (fix round 2) on work/f-284-glm-s49, the fix as `git diff HEAD~1`. Worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f284. `git write-tree` ef724a1e67d9dc0aa14da73aed53fa6c06e8a023 before and after the review, before this record was written. Untracked: the node_modules symlink only.
**Author / reviewer**: implementer is GLM. Reviewer is Claude Opus 5.5 as an independent subagent that wrote none of the code. Pass 2 was read whole.
**Result**: 1 defect, 0 smells, 0 nitpicks

## Commands and exits

| Command | Source | Exit and observation |
|---------|--------|----------------------|
| `python3 rev-f284c/mutate.py` | a copy of the HEAD store, its test and `sr.ts` under scratch `rev-f284c/copy`, node_modules symlinked, restored after each mutant | table below, unmutated copy 16 of 16 green, `cmp identical: True` |
| `npx vite-node ../probe.ts` | HEAD store and the M20 variant | 0, see D6 |
| `npx vitest run packages/core` | HEAD | 0, 61 files, 1223 tests |
| `npx tsc --build` | HEAD | 0 |
| `npx eslint packages/core/src` | HEAD | 0 |
| `python3 scripts/prose_check.py` | HEAD | 0, voice rules clean over 2016 files |
| `git diff --quiet HEAD` at the end | worktree | 0 |
| curl of dicom.nema.org PS3.3 current, sect_C.18.2 and sect_C.18.3 titles | standard | "C.18.2 Code Macro", "C.18.3 Composite Object Reference Macro" |

The worktree was never mutated. Mutants ran only on the scratch copy.

## Disposition of pass 2

| Finding | Status | Evidence |
|---------|--------|----------|
| D4 freeze asserted on the `putAnnotation` route only | closed | `expectFrozenState` now runs on the results of undo, redo, remove, batch put and refresh, and a new case writes through a batch-put record read off `undo[1]` and through a refreshed record, both throwing. M13 to M19 all red, plus M15b and M16b for the other stack of each of undo and redo |
| D5 CODE fixture cites C.18.3 | closed | test line 107 to 109 now reads "a CODE content item whose code is the PS3.3 C.18.2 Code Macro", and C.18.2 is the Code Macro on the standard |
| N6 one-phrase line in the AC6 comment | closed | the paragraph is reflowed |

## Mutation table

| ID | Mutation (annotation-state.ts) | Result | Tests that went red |
|----|--------------------------------|--------|---------------------|
| M13 | `putAnnotations` stores records without `freezeRecord` | red | batch case, batch and refresh freeze case |
| M14 | `refreshAnnotations` stores records without `freezeRecord` | red | refresh case, batch and refresh freeze case |
| M15 | `undoAnnotation` returns an unfrozen undo stack | red | undo case, refresh case |
| M15b | `undoAnnotation` returns an unfrozen redo stack | red | undo case, refresh case |
| M16 | `redoAnnotation` returns an unfrozen redo stack | red | redo case |
| M16b | `redoAnnotation` returns an unfrozen undo stack | red | redo case |
| M17 | `removeAnnotation` returns an unfrozen record list | red | remove case |
| M18 | `refreshAnnotations` returns an unfrozen record list | red | refresh case, batch and refresh freeze case |
| M19 | `putAnnotations` returns an unfrozen record list | red | batch case, batch and refresh freeze case |
| M20 | `capSteps` returns the trimmed stack without `freezeSteps` | survived | none |
| M21 | drop `Object.freeze(item.concept)` | red | freeze case |
| M22 | drop `Object.freeze(point)` | red | freeze case |
| M23 | drop `Object.freeze(item.points)` | red | freeze case |
| M24 | `freezeList` returns an unfrozen slice | red | seven cases |
| M25 | `pushHistory` drops `freezeSteps` before the cap | red | five cases |
| M26 | `createAnnotationState` returns fresh unfrozen arrays | red | six cases |

## Defects

### D6, the trim branch of the history cap is never asserted frozen, so a stack past the cap is writable
**Where**: packages/core/src/annotation-state.test.ts:517 and :534, against packages/core/src/annotation-state.ts:94
**What**: `capSteps` freezes the stack only on its trim branch, which runs on every push once the history holds 50 entries. Neither cap case calls `expectFrozenState`, and every case that does stays below the cap, so M20 (the trim branch returns `steps.slice(...)` unfrozen) keeps all 16 cases green. The probe after 51 puts reads `head undoLen 50 undoFrozen true pushThrew true` against `m20 undoLen 51 undoFrozen false pushThrew false`, so under M20 a caller's `push` onto the undo stack succeeds and grows it past the cap.
**Why it is wrong**: docs/lld/public-api.md:377 says every history list is frozen and that every push past the cap drops the oldest entry whatever the route. The trim branch is the steady state of any session past 50 edits, so it is the common route, not an edge. microscope section 2: a test that passes both ways is a defect. Same class as pass 1 D1 and pass 2 D4 on the one route both fixes missed.
**Evidence**: mutation row M20 and the probe line above.
**Scope and regression**: HEAD behaviour is correct, the gap is in the test. Smallest regression: call `expectFrozenState` on the state after the 51st put in the first cap case and on `walked`, `restored`, `undoneBloated` and `redoneBloated` in the second, which covers the trim branch through put, undo and redo.

## Smells

None.

## Nitpicks

None.

## Verified clean

- The fix diff touches only the test file and adds the pass 2 record. No runtime line of the store changed, so M1 to M12 from passes 1 and 2 stand on unchanged code and were not re-run.
- The two `as AnnotationState` casts added beside each `expectFrozenState` call follow a `toEqual` or `not.toBeNull` on the same value, so a null result still fails rather than passing through the cast.
- The new batch and refresh case reads `undo[1][0]` as the batch-put record, which is right: `undo[0]` is the empty list before the batch and `undo[1]` is the list the put of b pushed.
- vitest, tsc, eslint and the prose check exit 0.

## Limitations and handoff

- Browser halves of AC3 to AC6 are still not exercised, as in passes 1 and 2, because no page wiring exists in this slice.
- Next owner: implementer adds the D6 regression so M20 goes red, then pass 4 re-runs M20.

**Counts**: F-284 slice A1 pass 3, 1 defect, 0 smells, 0 nitpicks. Verdict: not clean.
