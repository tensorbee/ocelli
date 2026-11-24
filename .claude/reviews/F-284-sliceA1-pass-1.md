# F-284 slice A1 review, pass 1

**Reviewed**: HEAD a7f243d7 on work/f-284-glm-s49, `git diff HEAD~1` (parent 524534a9), worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f284, `git write-tree` ecd0bb9172c2bcb548d5d0b5e200f75f772b76c0 before and after the review. Untracked: the node_modules symlink only. The gitignored .claude/scratch AC6 harness was read and run.
**Author / reviewer**: implementer is another model (GLM per the progress note). Reviewer is Claude Opus 5.5 as an independent subagent. The reviewer read the implementer's progress note, so independence is limited to not having written the code.
**Result**: 3 defects, 1 smell, 5 nitpicks

## Acceptance challenged

- AC4, the cap. Independently derived with 60 batch commits then one remove: the undo depth stays 50 and 50 undos land on the list before commit 12 (r10), then undo refuses. Observed exactly that. A cap applied only in `putAnnotation` is rejected.
- AC6, the sharing bound. The harness rebuilt from HEAD source prints 60 reachable records, the HEAD~1 store prints 555. Mutation M8 (deep-copy every unchanged record on put) turns the permanent pin red, together with the identity test.
- Store model lifecycle combinations, through a temporary probe file (deleted after): undo after a batch that removed an image restores the very prior list by identity and redo restores the batch list by identity. Refresh keeps `undo` and `redo` by identity, then undo drops the refreshed tree (expected, refresh is not an entry) and redo brings it back. A put, a batch put and a remove each clear a non-empty redo stack. Undo of a remove restores the same record object. A caller write to the root `children` array, the root `concept`, a CODE item's `code` and a NUM's `number` all throw. The input tree passed to a put is not frozen. All passed on HEAD.
- D13: `packages/core/src/sr.ts` is not in the diff, `contentTree` is called unchanged, and the store freezes the copy `contentTree` returns rather than the caller's tree.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node --expose-gc .claude/scratch/ac6-harness.mjs` x3 | prebuilt bundle in scratch | now | 0, peak 57,991,264 to 57,991,736, above baseline 45,012,112 to 45,025,712, 60 records |
| esbuild of `.claude/scratch/ac6-harness.ts` from HEAD, run x4 | HEAD annotation-state.ts | now | 0, peak 57,991,744 to 57,992,864, 60 records |
| esbuild of `ac6-harness-old.ts`, run x1 | scratch copy of the pre-slice store | now | 0, peak 895,684,856, 555 records |
| temporary `zz-rev-lifecycle.test.ts`, 8 cases | HEAD store | now, file deleted after | 0, 8 passed (one case first failed on the reviewer's own wrong expectation r9, corrected to r10 by arithmetic) |
| mutation runner, 12 mutations on a copy, cp back, cmp | HEAD store, `annotation-state.test.ts` | now | table below, cmp identical, `git diff --quiet HEAD` exit 0 |
| `npx vitest run packages/core` | HEAD | now | 0, 61 files, 1222 tests |
| `npx tsc --build` | HEAD | now | 0 |
| `npx eslint packages/core/src` | HEAD | now | 0 |
| `bin/ocelli.sh gate lint` | HEAD | now | 0, ALL GREEN |
| `bin/ocelli.sh gate types` | HEAD | now | 0, ALL GREEN |
| `bin/ocelli.sh gate guards` | HEAD | now | 0, ALL GREEN |
| `bin/ocelli.sh gate prose` | HEAD | now | 0, voice rules clean over 2014 files |

The recorded figure in the source comment (peak 58,131,048, the largest of four runs) is within 0.25 percent of the reviewer's runs on the same node v24.13.0. The reviewer's largest above-baseline figure, 45,025,712, sits 1,920 bytes above the recorded range's top of 45,023,792, which is run-to-run noise and leaves the 120,000,000 bound with more than a twofold margin. The 895,823,576 and 555 baseline figures reproduce to within 0.02 percent and exactly.

## Mutation table

| ID | Mutation (annotation-state.ts) | Result | Tests that went red |
|----|--------------------------------|--------|---------------------|
| M1 | drop `Object.freeze(item)` in freezeTree | survived | none |
| M2 | drop `Object.freeze(item.children)` | survived | none |
| M3 | drop `Object.freeze(item.code)` | survived | none |
| M4 | `removeAnnotation` keeps `state.redo` | survived | none |
| M5 | `putAnnotations` keeps `state.redo` | survived | none |
| M6 | `putAnnotations` skips a refused put once an earlier put was accepted | survived | none |
| M7 | `putAnnotations` checks only the first removal id | survived | none |
| M8 | `putAnnotation` deep-copies every unchanged record (AC6) | red | AC6 pin, identity sharing |
| M9 | `refreshAnnotations` clears redo | red | refresh case |
| M10 | each history entry is a fresh copy of the list | red | identity sharing |
| M11 | `refreshAnnotations` appends an unknown id | red | refresh case |
| M12 | batch re-put keeps the record's original position | survived | none (behaviour unspecified, see N4) |

## Defects

### D1, the freeze test passes with the tree items, the child arrays and CODE concepts left mutable
**Where**: packages/core/src/annotation-state.test.ts:294, against packages/core/src/annotation-state.ts:52, :54, :59
**What**: the test writes to `record.id`, `record.frameOfReference`, one point, the points array, one concept and the two lists. It never writes to a content item's own field, to a `children` array, or to a CODE item's `code`. M1, M2 and M3 each leave those mutable and all 15 cases stay green. With M1 a caller can run `record.tree.children[0].points = []` on a record in `state.records`, and the same object sits in every history entry, so history changes.
**Why it is wrong**: plan lead ruling S6 asks for frozen stored records with a unit case, and AC6's rejected wrong implementation names "mutable alias". The LLD says the whole tree is frozen. microscope section 2: a test that passes both ways is a defect.
**Evidence**: mutation rows M1 to M3. The reviewer's probe confirms HEAD itself does throw on all three writes.
**Scope and regression**: HEAD behaviour is correct, the gap is in the test. Smallest regression: in the freeze case, assert a throw on `(group as {graphic: string}).graphic = "POINT"`, on `(record.tree.children as ContentItem[]).push(...)`, and on a CODE child's `code.meaning`, which needs a CODE item in the fixture.

### D2, redo clearing on `removeAnnotation` and `putAnnotations` is asserted only from an empty redo stack
**Where**: packages/core/src/annotation-state.test.ts:198 (and the batch case at :208, which never checks redo)
**What**: `expect(removed?.redo).toEqual([])` runs on a state whose redo was already empty, so it passes when `removeAnnotation` returns `state.redo` (M4). No case checks redo after a batch put at all (M5). Both mutants keep the suite green while a remove or a Load marks after an undo would leave a redo that re-applies a stale list over the new one.
**Why it is wrong**: plan State transitions row "A new committed put, or a batch put: Redo discarded", Ownership row "redo empties on a new change", and AC3's rejected "a redo that re-erases". microscope section 2.
**Evidence**: mutation rows M4 and M5. The reviewer's probe shows HEAD clears a one-entry redo on all three commit routes.
**Scope and regression**: test gap only. Smallest regression: undo once, then remove and batch-put from that state and assert `redo` has length 0 and `redoAnnotation` refuses.

### D3, whole-batch refusal is tested only with one-element lists
**Where**: packages/core/src/annotation-state.test.ts:227
**What**: every refused batch in the case carries a single put or a single removal. M6 (accept the batch once one put passed, skipping a later refused tree) and M7 (validate only the first removal id) both stay green. Under either, a Load marks with one malformed group commits a partial load as a history entry.
**Why it is wrong**: the docstring at annotation-state.ts:151-153 and the LLD both say a refused put tree or a removal naming no record refuses the whole batch. microscope section 2.
**Evidence**: mutation rows M6 and M7. HEAD refuses both mixed lists in the reviewer's probe.
**Scope and regression**: test gap only. Smallest regression: one valid put followed by a refused tree, and a valid removal followed by `"missing"`, each returning null with `state.records` and `state.undo` unchanged.

## Smells

### S1, the LLD and the module header state a record shape the store neither enforces nor uses in its own tests
**Where**: docs/lld/public-api.md:377 ("One record holds one image, and its tree is a container of one group per mark"), packages/core/src/annotation-state.ts:9-10
**What**: the store accepts any tree `contentTree` accepts. The slice's own fixture `report()` stores a NUM directly under the root, not a per-mark group, and no page writes records yet. A reader of the LLD would take the shape as a store invariant and skip validating it in the slice B record builder.
**Failure mechanism**: the record builder (slice A2 or B) is the only place the shape can come from, and the LLD sentence tells its author the store already guarantees it.
**Smallest fix**: say it as the caller's contract, for example "The page puts one record per image, whose tree is a container of one group per mark. The store does not check the shape." Same for the header comment.

## Nitpicks

- **N1** docs/lld/public-api.md:377 "so a write to a returned record throws". A record `annotationsForFrame` returns is a fresh unfrozen copy (probe: `Object.isFrozen` false), so the sentence holds only for records read off `state.records`. Name that.
- **N2** packages/core/src/annotation-state.ts:270 "The record list from before the latest successful put." Undo now also reverses a remove and a batch put, and skips a refresh. Say "latest history entry".
- **N3** packages/core/src/annotation-state.ts:15-24 calls the figure "peak heap". The harness samples `heapUsed` after `gc()` at each put (.claude/scratch/ac6-workload.ts:64 and :74), so it is the largest retained heap, not a transient peak inside a put. The input ring and its copy are under a megabyte, far inside the margin, so only the word is off.
- **N4** packages/core/src/annotation-state.ts:150 an id in both lists is re-put at the end of `records` (probe: `b,a` from `a,b`), while `putAnnotation` replaces in place. Insertion order is part of `annotationsForFrame`'s contract. Either pin the order or state it. M12 shows nothing pins it.
- **N5** packages/core/src/annotation-state.ts:30 `AnnotationRecord` has mutable fields, so a write the runtime refuses compiles. `readonly` fields would move the refusal to compile time for slice B's page code without breaking any reader.

## Verified clean

- API surface against the plan's Proposed new public surface and lead rulings: `ANNOTATION_HISTORY_CAP = 50`, `removeAnnotation(state, id)`, `putAnnotations(state, puts, removedIds)` with removals first then puts and one history entry, `refreshAnnotations(state, puts)` with `undo` and `redo` kept by identity. All four exported from index.ts and listed in index.test.ts PUBLISHED.
- The cap is applied on every push: put, remove, batch, refresh (none), undo onto redo, redo onto undo, including the bloated-stack cases.
- Identity sharing of unchanged records and earlier history entries, and that a put copies only the named tree.
- `contentTree` unchanged and called unchanged (D13), and the caller's input tree is not frozen.
- Refusals leave `state` unwritten on every route.
- AC6 figures reproduced from a fresh build of HEAD source, and the permanent pin goes red under a deep-copy store (M8).
- LLD sentences on the cap, remove, batch and refresh refusals checked against behaviour. README, use.html and more.html: no sentence made false by this slice (use.html:977-986 and more.html:629-633 list only F-095 functions, which still exist).
- Gates lint, types, guards, prose and vitest, tsc, eslint all exit 0.

## Limitations and handoff

- No page wiring, record builder, sculpt or eraser code exists in this slice, so the browser halves of AC3 to AC6 are not exercised.
- use.html does not yet document the four new exports. That is step 10 work at story close, not a false sentence today.
- AC6 heap figures depend on node v24.13.0 and host state. The reviewer ran on the same node version.
- Next owner: implementer adds the D1 to D3 regressions and rewords S1, then a fresh pass 2 re-runs M1 to M7 and M12.
