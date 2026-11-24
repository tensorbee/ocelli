# F-284 slice A1 review, pass 2

**Reviewed**: HEAD 482d6b9e (fix round 1) on work/f-284-glm-s49, the fix as `git diff HEAD~1` and the slice as `git diff HEAD~2` (parent 524534a9). Worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f284. `git write-tree` d2d7ce72c7819db2ed8033886faea1b4997b3601 before and after the review. Untracked: the node_modules symlink only.
**Author / reviewer**: implementer is GLM. Reviewer is Claude Opus 5.5 as an independent subagent that wrote none of the code. Pass 1 was read whole.
**Result**: 2 defects, 0 smells, 1 nitpick

## Commands and exits

| Command | Source | Exit and observation |
|---------|--------|----------------------|
| esbuild of `.claude/scratch/ac6-harness.ts` from HEAD, `node --expose-gc` x3 | HEAD store with readonly fields | 0 each, peak 57,991,656 to 57,992,400, above baseline 45,012,760 to 45,018,104, 60 reachable records |
| `node --expose-gc .claude/scratch/ac6-harness.mjs` | prebuilt bundle | 0, peak 57,991,736, 60 records |
| `python3 rev-f284b/mutate.py` | copy of HEAD store, cp back | table below, `cmp identical: True` |
| probe `probe-head.mjs` and `probe-m13.mjs` | HEAD store and the M13 copy | 0, see D4 |
| `npx vitest run packages/core` | HEAD | 0, 61 files, 1222 tests |
| `npx tsc --build` | HEAD, references include examples/viewer-react and examples/folder-viewer | 0 |
| `npx eslint packages/core/src` | HEAD | 0 |
| `bin/ocelli.sh gate lint` | HEAD | 0, ALL GREEN |
| `bin/ocelli.sh gate types` | HEAD | 0, ALL GREEN |
| `bin/ocelli.sh gate guards` | HEAD | 0, ALL GREEN |
| `bin/ocelli.sh gate prose` | HEAD | 0, ALL GREEN |
| `git diff --quiet HEAD` after the mutation run and at the end | worktree | 0 |
| curl of dicom.nema.org PS3.3 current, sect_C.18.2, C.18.3, C.18.6 | standard | C.18.2 Code Macro, C.18.3 Composite Object Reference Macro, C.18.6.1.2 Graphic Type |

## Disposition of pass 1

| Finding | Status | Evidence |
|---------|--------|----------|
| D1 freeze test misses item fields, children arrays, CODE code | closed | freeze case now writes `group.graphic`, pushes onto `record.tree.children`, writes a CODE child's `code.meaning`. M1, M2, M3 all red |
| D2 redo clearing asserted only from empty redo | closed | remove and batch cases now undo first, assert redo length 1, then 0 after the commit, and that redo refuses. M4, M5 red |
| D3 whole-batch refusal only with one-element lists | closed | valid put then refused tree, `["a","missing"]`, and a valid put with a bad removal all return null with records and undo unchanged. M6, M7 red |
| S1 record shape stated as a store invariant | closed | LLD line 377 and the module header now say it is the caller's contract that the store does not check |
| N1 returned record write throws | closed | LLD names records read off the state, and the first case asserts `Object.isFrozen` false for a listed copy and true for a stored record |
| N2 undo docstring | closed | now "the latest history entry" |
| N3 "peak heap" wording | closed | header and AC6 test comment now say largest retained heap sampled after `gc()` |
| N4 re-put order unpinned | closed | docstring states both orders, the re-put case expects `["b","a"]`, the batch case's `["a","c"]` pins in-place replacement. M12 red |
| N5 mutable record fields | closed | fields are `readonly`. tsc --build is green over packages/core, its test config, packages/react, examples/viewer-react and examples/folder-viewer. The more.html and use.html snippets only call functions and write no field. The AC6 harness rebuilt from HEAD runs and reproduces 60 records |

## Defects

### D4, the freeze is asserted only on the `putAnnotation` route, so a batch put or refresh can store a mutable record that rewrites history
**Where**: packages/core/src/annotation-state.test.ts:357, against packages/core/src/annotation-state.ts:185, :241, :214, :252, :197, :282, :296
**What**: the freeze case builds every record with `putAnnotation`. M13 (`putAnnotations` stores the record without `freezeRecord`) and M14 (same in `refreshAnnotations`) both keep all 15 cases green. The probe shows the consequence under M13: a record from a batch put is not frozen, a write of `number = 999` through `state.undo[1][0]` succeeds, and the undo then restores 999 instead of 1. HEAD refuses the write and restores 1. M15 to M19 (no freeze on the undo and redo stacks undo and redo return, or on the record lists remove, refresh and batch return) also survive.
**Why it is wrong**: the LLD at docs/lld/public-api.md:377 says every stored record, its whole tree, and every record list and history list is frozen, and plan lead ruling S6 asks for frozen stored records with a unit case. The batch put is the Load marks route and the refresh is Save marks, so they are not secondary. microscope section 2: a test that passes both ways is a defect. Same class as pass 1 D1 on the other routes.
**Evidence**: mutation rows M13 to M19, and `head recordFrozen true writeThrew true undoRestores 1` against `m13 recordFrozen false writeThrew false undoRestores 999`.
**Scope and regression**: HEAD behaviour is correct, the gap is in the test. Smallest regression: a helper asserting `Object.isFrozen` on a state's records list, each record, its tree and its undo and redo arrays, applied to the results of `putAnnotations`, `refreshAnnotations`, `removeAnnotation`, `undoAnnotation` and `redoAnnotation`, plus one write that throws on a batch-put tree and a refreshed tree.

### D5, the new CODE fixture cites the wrong PS3.3 section
**Where**: packages/core/src/annotation-state.test.ts:107
**What**: the `coded()` docstring says "a PS3.3 C.18.3.1 CODE content item". C.18.3 is the Composite Object Reference Macro. The CODE content item's Concept Code Sequence is the Code Macro, C.18.2.
**Why it is wrong**: CLAUDE.md asks fixtures to cite their DICOM section, and microscope section 3 treats a doc comment as a checkable claim. A false citation is worse than none, because the next reader follows it.
**Evidence**: dicom.nema.org PS3.3 current, sect_C.18.2.html titled "C.18.2 Code Macro", sect_C.18.3.html titled "C.18.3 Composite Object Reference Macro". The neighbouring C.18.6.1.2 Graphic Type citation is correct.
**Scope and regression**: comment only, introduced by the fix commit. Change it to PS3.3 C.18.2.

## Smells

None.

## Nitpicks

- **N6** packages/core/src/annotation-state.test.ts:497-501 the rewrap leaves a one-phrase line, "This test pins" then "the sharing" then "the bound stands on". Reflow the paragraph.

## Mutation table

| ID | Mutation (annotation-state.ts) | Result | Tests that went red |
|----|--------------------------------|--------|---------------------|
| M1 | drop `Object.freeze(item)` in freezeTree | red | freeze case |
| M2 | drop `Object.freeze(item.children)` | red | freeze case |
| M3 | drop `Object.freeze(item.code)` | red | freeze case |
| M4 | `removeAnnotation` keeps `state.redo` | red | remove case |
| M5 | `putAnnotations` keeps `state.redo` | red | batch case |
| M6 | `putAnnotations` skips a refused tree once an earlier put was accepted | red | whole-batch refusal |
| M7 | `putAnnotations` checks only the first removal id | red | whole-batch refusal |
| M12 | batch re-put keeps the record's original position | red | re-put case |
| M13 | `putAnnotations` stores records without `freezeRecord` | survived | none |
| M14 | `refreshAnnotations` stores records without `freezeRecord` | survived | none |
| M15 | `undoAnnotation` returns an unfrozen undo stack | survived | none |
| M16 | `redoAnnotation` returns an unfrozen redo stack | survived | none |
| M17 | `removeAnnotation` returns an unfrozen record list | survived | none |
| M18 | `refreshAnnotations` returns an unfrozen record list | survived | none |
| M19 | `putAnnotations` returns an unfrozen record list | survived | none |

M8 to M11 were red in pass 1 and the code they mutate is unchanged by the fix, so they were not re-run.

## Verified clean

- The fix diff touches only the test, the store's comments and type, and one LLD sentence. No runtime line of the store changed.
- `readonly` on `AnnotationRecord` breaks no consumer. The two casts in the freeze case are the only writes, and they are deliberate.
- AC6 figures reproduce from a fresh build of HEAD, within the recorded range and far inside the 120,000,000 byte bound.
- The LLD and header wording on the caller's record-shape contract, the listed copy and the insertion order match observed behaviour.
- The four gates, vitest, tsc and eslint exit 0.

## Limitations and handoff

- Browser halves of AC3 to AC6 are still not exercised, as in pass 1, because no page wiring exists in this slice.
- Next owner: implementer adds the D4 regression so M13 to M19 go red and corrects the D5 citation, then pass 3 re-runs M13 to M19.

**Counts**: F-284 slice A1 pass 2, 2 defects, 0 smells, 1 nitpick. Verdict: not clean.
