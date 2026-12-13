# F-300 slices C and D, review pass 8

Reviewer: independent agent, not the author.

Tree reviewed: staged `bae31dfdc223ac0bc60d9024a657a3fe5045a764`, read as a
delta against pass 7's tree 5ce9308f.

The probes and mutations ran in a private worktree under the scratchpad, which
has since been removed. The canonical index was not touched.

**Count: 0 defects, 0 smells, 0 nitpicks.**

## Scope of the delta

`git diff 5ce9308f bae31dfd` touches two files and nothing else:

- **`crates/ocelli-dicom/src/frame_presentation.rs`:**
  - the reworded doc comment on `frame_lut_tables`
  - the `IndexStats::memo` field, updated once per frame alongside `slots`
  - the two `stats.memo` asserts
  - the new test `a_shared_item_is_hashed_once_per_signedness`
- **`docs/lld/frame-open.md`:** the reworded sentence.

## Mutations

Every file was restored after each run. `lut_table_tests` is green on the tree
as staged: 8 passed.

| Mutation | Result |
|---|---|
| M5, every source recurs | **red**, `a_recurring_table_is_hashed_once_however_the_frames_interleave` and `the_kept_index_compares_linearly_in_the_frames`. Two tests, as the implementer said. Pass 7 S1 is resolved |
| M4, memo hit ignores identity | green. Still equivalent, as pass 7 found: `MultiframeMetadata::resolve` checks the shared group across all frames, so each sequence has at most one recurring element |
| M2c, memo hit ignores signedness | red, the new `a_shared_item_is_hashed_once_per_signedness` and `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness` |
| M1, memo off | red, two tests |
| M6, nothing recurs | red, two tests |

## The reworded sentences

Both texts now say the bytes hashed are at most twice the LUT Data the body
carries, once per signedness a shared item is read with. That is true:

- The memo key is the element plus signedness, so a recurring element is
  hashed at most twice. Only one recurring element exists per sequence.
- Modality signedness is fixed per instance, so a shared Modality item is
  hashed once.
- Every per-frame item is hashed once, by its own frame, including on the
  cap-miss path.

This matches my pass 7 measurement: 262,144 bytes hashed for a 131,072-byte
item, with the memo holding 2 entries. The new test asserts those same numbers.
