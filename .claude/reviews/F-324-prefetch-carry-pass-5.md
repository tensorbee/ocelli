# F-324 review, pass 5

**Reviewed**: the working tree of `/data/projects/ocelli-wt/f324` against
`c0b6c3a7`, which is `git diff c0b6c3a7`, 17 files, 1343 insertions and 42
deletions, sha256 `c05bfbfc050a63c7255e53b9a163fe76935a11c4efe4824e930855623cf72bb2`.
The code is `HEAD` `1acee97c` (tree
`53202d525120a9c9925c648c77a44dee75dd2ebb`), and the two unstaged files are
`.claude/plans/F-324-design.md` and `docs/sprints/AS_BUILT.md`, the pass-4
fixes. The index tree equals `HEAD^{tree}`, and `git status --porcelain=v1`
shows only those two tracked modifications plus the untracked pass-4 review
and the ignored `.venv`, `node_modules` and `tools/bench/node_modules`.
**Author / reviewer**: the author is the agent that produced `1acee97c` and
the pass-4 fixes. This pass is an independent reviewer and authored none of
the reviewed material, the plan, the pass-1 to pass-4 reviews or the
integration. Author identity cannot be established from the tree.
**Result**: 0 defects, 0 smells, 3 nitpicks.

Environment: native Linux, no GPU and no browser,
`CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324`, `-j 3`. Every
mutation and probe ran in `/tmp/opencode/f324-p5` with
`CARGO_TARGET_DIR=/tmp/opencode/p5-target`. No tracked file was edited.

## Pass 4 findings

- **D1, the plan header.** Resolved. `.claude/plans/F-324-design.md:3-5` now
  says `approved`, `E17.18`, `S53.1`, and `:8` names the operator decision of
  2026-12-16. The allocation row at `docs/sprints/allocation.json:7024-7041`,
  `docs/sprints/BACKLOG.md:511`, `docs/sprints/CURRENT_SPRINT.md:12`,
  `docs/sprints/SPRINT_PLAN.md:905` and `docs/sprints/AS_BUILT.md:9571` all
  agree on E17.18 and S53.1. The allocation note says "Operator decision
  2026-12-16, land everything from the F-322 CPU work", which supports the
  plan's line.
- **N1, the test count.** Resolved. The plan at `:194` says 134 passed and 38
  `ocelli-cache` lib tests. Both runs return those figures.
- **N2, the line citations.** Resolved. `keep_voi_lut` is at
  `crates/ocelli-wasm/src/session.rs:985`, the show restore is at
  `:1153-1156`, and `Session::cache_frame` is at `:448-520`. The accept doc's
  charge sentence starts at `:760` and runs to `:769`. The plan's `760-765`
  is the first six lines of that ten-line sentence, see N3.
- **N3, the no-change wording.** Resolved. The plan at `:267` and the
  AS_BUILT at `:9605-9608` say no drawn bytes change today and the
  duplicate-key pressure now counts the kept mask and table. The probes below
  return 105 and 112 with the carry and 16 without it for both routes.

## Acceptance challenged

- **The F-323 guards against the F-324 carry.** The only writers of an
  entry's mask are the guarded mask arm (`session.rs:849-864`) and the carry
  (`:511-514`). The only writers of its table are the guarded `keep_voi_lut`
  (`:985-1012`) and the carry (`:513`). The mask arm attaches only to the
  entry that answers for the displayed content id and extent, and the mask's
  extent must equal the displayed extent (`:828`). `keep_voi_lut` filters the
  adopted payload on index and content (`:986-991`) and checks residency by
  content and both axes (`:995-1002`). So an entry's mask and table belong to
  the content id and extent it holds. The carry requires the new commit's
  content id, columns and rows to equal the resident entry's (`:506-511`
  through `image.rs:916-920`), so the new entry's state belongs to its own
  content id and extent. The carry cannot attach a mask or table where F-323
  says it must not. A replacement of other content or another extent takes
  nothing, which AC3 and the F-323 tests show.
- **The F-323 tests are not vacuous on this tree.** Restoring both pre-fix
  accept bodies fails 9 of the 10 (P5), the same count the F-323 AS_BUILT
  claims. Swapping both accept arms' axes fails 3 (P1), including the
  non-square mask charge and the transposed VOI extent. Ignoring
  `keep_voi_lut`'s content half fails 1 (P3), ignoring its index half fails 1
  (P4). Removing the shared predicate's content half fails 10 wasm tests (M5)
  and the cache mismatch test, removing its extent half fails 4 wasm tests
  (M6) and two cache integration tests. The one F-323 test that P5 does not
  move, `a_non_square_frame_is_charged_its_mask_beside_its_samples`, is moved
  by P1, so every one of the ten is load-bearing.
- **The F-324 tests are not vacuous.** Removing the carry fails 6 (M4). A
  `get`-based preserve fails the refused and displaces tests (M1). The carry
  on the commit path fails the AC8 extension (M9). A displayed-index-only
  carry fails AC6 and AC12 (M11).
- **The charge and the event contract.** A same-content same-extent re-cache
  re-admits the same bytes, emits one `Displaced` with the old entry's bytes,
  evicts nothing and refuses nothing. AC4's budget of exactly 121 rejects a
  doubled mask charge. `would_admit` runs before the previous value is removed
  (`crates/ocelli-cache/src/lru.rs:181-189`), and the preserved value has
  exactly the old entry's bytes, so the refusal boundary is unchanged.
- **The duplicate-key pressure.** `cached_session(&[key(5, 0), key(5, 0)])`,
  commit index 0, accept the mask, then `cache_frame` index 1 gives `used`
  105 before and 105 after with the carry, and 105 then 16 with the carry
  removed. The table route gives 112 before and 112 after with the carry, and
  112 then 16 without. The AS_BUILT's "the cache pressure now counts the kept
  mask and table" is true for both routes.
- **The integration's one code change.** The removed `cache_at` helper is
  byte-identical in body to the remaining one at `session.rs:4220`. One
  `fn cache_at` remains, so no test changed meaning.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324 cargo test -p ocelli-wasm -j 3 --lib` | worktree, `c0b6c3a7` to working tree | executed now | exit 0, 134 passed, 0 failed |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324 cargo test -p ocelli-cache -j 3` | worktree | executed now | exit 0, 38 lib, 24 bricks, 4 budget, 3 content_id, 21 image_cache, 2 invariants, 10 shape, 13 telemetry and 0 doc tests passed |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324 cargo fmt --all -- --check` | worktree | executed now | exit 0 |
| `python3 scripts/backlog_check.py` | worktree | executed now | exit 0, `OK: 347 F-IDs, 264 done, 5 hooks scheduled in Phase 1, 2 import defects declared` |
| `.venv/bin/python scripts/gen_sprint_plan.py --check` | worktree | executed now | exit 0, `OK: 306 planned F-IDs, sprint assignment and estimate agree, 23 milestone summary line(s) and 83 goal line(s) match the allocation` |
| `python3 scripts/prose_check.py` | worktree | executed now | exit 0, `OK: voice rules clean over 2500 file(s)` |
| copy baseline | `1acee97c` in `/tmp/opencode/f324-p5` | executed now | exit 0, 134 passed |
| M4, carry removed | copy, `session.rs` | executed now | exit 101, 128 passed, 6 failed: AC1, AC2, AC4, AC5, AC6, AC12 |
| M5, content half removed from `committed_answers` | copy, `image.rs` | executed now | exit 101, wasm 124 passed and 10 failed: the five F-323 replacement and disable tests, the `keep_voi_lut` content guard, AC3, `displaced_and_released_frames_are_not_counted_as_evictions`, `residency_is_not_a_use` and `show_resident_displays_and_stale_refuses`. Cache lib 37 passed and 1 failed: `peek_does_not_remove_a_mismatched_entry` |
| M6, extent half removed | copy, `image.rs` | executed now | exit 101, wasm 130 passed and 4 failed: the two F-323 extent tests, AC3 and `residency_is_not_a_use`. Cache 19 passed and 2 failed: `a_committed_cache_answers_for_its_own_content_and_extent` and `residency_on_the_committed_tier_is_not_a_use` |
| M1, `get`-based preserve | copy | executed now | exit 101, 132 passed, 2 failed: the refused re-cache and the displaces test |
| M9, the carry on `cache_committed_frame` | copy | executed now | exit 101, 133 passed, 1 failed: `an_omitted_mask_leaves_the_newly_committed_frame_unmasked` |
| M11, the carry only for the displayed index | copy | executed now | exit 101, 132 passed, 2 failed: AC6 and AC12 |
| P1, both accept arms' axes swapped | copy | executed now | exit 101, 131 passed, 3 failed: the non-square mask charge, the transposed VOI extent and `a_mask_extent_that_only_swaps_the_axes_refuses` |
| P3, `keep_voi_lut`'s content half ignored | copy | executed now | exit 101, 133 passed, 1 failed: the content guard |
| P4, `keep_voi_lut`'s index half ignored | copy | executed now | exit 101, 133 passed, 1 failed: the index guard |
| P5, both pre-fix accept bodies restored | copy | executed now | exit 101, 125 passed, 9 failed: the nine F-323 tests the pre-fix bodies move, matching the AS_BUILT's "Nine fail on the pre-fix bodies" |
| duplicate-key mask probe, `cached_session(&[key(5, 0), key(5, 0)])` | copy, probe appended | executed now | with the carry `PROBE duplicate used_before=105 used_after=105`, with the carry removed `105` then `16` |
| duplicate-key table probe | copy, probe appended | executed now | with the carry `PROBE duplicate-table used_before=112 used_after=112`, with the carry removed `112` then `16` |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, the plan's table charge breakdown omits the entry bytes

**Where**: `.claude/plans/F-324-design.md:69`.

**What**: it says the table charge of 96 is "`size_of::<LutDescriptor>()` 64
and two `Rc` counters 16". 64 plus 16 is 80. The 96 also includes the two
entries at two `f32` each, 16 bytes, as the formula at `:34` states. The 96
and the 112 are right.

**Why**: a reader who adds the parenthetical gets 80 and distrusts the charge.
The smallest fix is "64, two `Rc` counters 16 and the two entries 16".

**Evidence**: `crates/ocelli-cache/src/image.rs:519-523` charges
`entry_count() * 2 * size_of::<f32>()` plus 64 plus 16, and the duplicate-key
table probe printed `used_before=112` for a two-entry table.

### N2, the LLD calls the table's `Rc` shared

**Where**: `docs/lld/cache.md:533-534`.

**What**: "each one shared `Rc` holding" is true for the mask, which the
session and the raster also hold (`session.rs:836-841`), and not for the
table, whose `Rc` is created at `:947` and held by the entry alone, while the
viewport installs a deep clone (`:946`, `:1022`). The plan's own ownership row
at `:166` says the table's `Rc` is the entry's own. The charge counts one
holding each, so the charge is right.

**Why**: a normative LLD sentence that says the table's holding is shared can
mislead a later change to the table's ownership or charge. The smallest fix is
"the mask's shared `Rc` holding and the table's entry-owned `Rc` holding".

**Evidence**: `crates/ocelli-cache/src/image.rs:478` and `:494` return the
mask and table handles, and the plan `:166` distinguishes them.

### N3, the plan's post-change locator sentence contradicts itself and stops mid-sentence

**Where**: `.claude/plans/F-324-design.md:48`.

**What**: "Every source line citation in this plan ... is a `ffe97ca9`
pre-change line number" is contradicted by the post-change numbers in the same
sentence, 824, 760-765, 985, 1153-1156 and 448-520. And "the accept doc quoted
above is at 760-765" stops at `:765`, while the reworded charge sentence runs
from `:760` to `:769`.

**Why**: a reader following the blanket statement treats the post-change
numbers as pre-change, and one checking the accept doc finds a truncated
range. The smallest fix is "Source line citations elsewhere in this plan are
..." and 760-769.

**Evidence**: `session.rs:760-769` for the accept doc, and `:985`, `:1153-1156`
and `:448-520` for the other three constructs.

## Verified clean

- **The carry, `crates/ocelli-wasm/src/session.rs:499-515`.** It runs after
  the ticket, length, viewport, epoch, stack-key, shape and zero-budget checks
  (`:457-489`), so a refused frame never peeks. It reads through `peek`, so it
  moves no recency and removes no mismatched entry. It sets only the new
  value's mask and table handles. It leaves `adopted_payload`, `self.mask`,
  `mask_enabled`, the installed table, the raster, the generation, the
  selection and the readback untouched, which AC12 and the M2 and M3 receipts
  from pass 2 pin.
- **The one predicate, `crates/ocelli-cache/src/image.rs:916-920`.** `get`
  (`:924-934`), `peek` (`:943-947`) and `is_resident` (`:956-958`) share
  `committed_answers`, which compares the content id, columns and rows
  exactly. `is_resident` is `peek(...).is_some()`, so the accept arms and the
  carry cannot diverge. `peek` reads `Lru::peek` (`lru.rs:279-281`), which
  does not tick, and `get` reads `Lru::get` (`lru.rs:216-221`), which does.
- **F-323's guards, `session.rs:849-864` and `:985-1012`.** The mask arm
  builds the source from the adopted payload and calls `is_resident` before
  the remove. `keep_voi_lut` filters the adopted payload on index and content,
  takes the extent from it, and calls `is_resident` before the remove. The
  pre-fix bodies fail 9 of the 10 F-323 tests, the axis swap fails 3, and each
  guard half fails 1.
- **No cross-identity carry.** The only mask writer is the mask arm, and the
  only table writers are `keep_voi_lut` and the carry. The carry requires the
  same content id and both axes, and the accept arms require the displayed
  content and extent, so an entry's presentation state always belongs to its
  own content id and extent. A mask accepted for a non-square frame is charged
  to that frame only (the F-323 non-square test), and a same-content
  transposed extent takes neither (the F-323 transposed test).
- **The charge, `image.rs:513-529`.** The sample count times 4, plus the
  mask's `heap_bytes` and descriptor and one `Rc` holding, plus the table's
  entry bytes and descriptor and one holding, all saturating. The carry
  clones the resident entry's handles, the insert displaces and releases the
  old entry, and the new entry charges the same bytes. Observed 105, 121 and
  217 in the passing tests, and 112 for the one-table fixture. No double
  charge and no undercharge.
- **Events and eviction.** A same-content same-extent re-cache emits one
  `Displaced` whose payload is the old entry's bytes, evicts nothing, refuses
  nothing and leaves `used` and the band unchanged. A refused insert changes
  nothing (`lru.rs:181-189`), and the refused test keeps `used` 105, the entry
  resident and its mask attached. `note_counters` ignores a displacement.
- **The LLD edits against the code.** `docs/lld/cache.md:524-528` names
  `peek`, the shared `committed_answers` predicate and `is_resident` through
  `peek`, matching `image.rs:916-920`, `:943-947` and `:956-958`.
  `cache.md:533-539` names the samples, mask and table and the three-part
  charge, matching `image.rs:410-423` and `:513-529`. `cache.md:546-552`
  names `cache_frame` as a filler and the carry, and says a full commit
  carries nothing over, matching `session.rs:511-515` and the bare insert at
  `:689-690`. `cache.md:558-559` matches `image.rs:956-958` and
  `lru.rs:279-281`. `docs/lld/public-api.md:849-851` and
  `docs/lld/viewport.md:700-702` match `session.rs:511-514`.
- **The ledger.** `backlog_check` reports 347 F-IDs and 264 done, and
  `gen_sprint_plan.py --check` reports the sprint assignment, estimate, 23
  milestone lines and 83 goal lines agree. The F-324 rows agree with each
  other: E17.18, S53.1, Rust, 1w, milestone M23, depends on E17.8 and F-301,
  done on 2026-12-16, and the sprint summary is 3 stories and 5
  engineer-weeks.
- **The AS_BUILT entry against the tests.** Every test it names exists:
  `an_omitted_mask_leaves_the_newly_committed_frame_unmasked`
  (`session.rs:5699`), the nine F-324 session tests (`:6935`, `:6958`, `:6981`,
  `:7043`, `:7074`, `:7156`, `:7207`, `:7257`, `:7309`) and the two cache tests
  (`image.rs:1147`, `:1175`). The AC8 extension covers both the mask and the
  table variant. The claims about the carry, `peek`, the shared predicate, the
  bare commit, the mutation proofs, the fixture provenance, the tier row and
  the LLD files are true.
- **The plan header and the pass-4 fixes.** The header is approved, E17.18,
  S53.1. The test count is 134 and 38. The line citations are at
  `session.rs:985`, `:1153-1156` and `:448-520`. The no-change wording is
  true on the duplicate-key route.
- **The worker comments.** `packages/core/src/stack-render.worker.ts:61-64`,
  `:910-918` and `packages/core/src/stack-render.worker.test.ts:407-410` now
  say a first prefetch of a non-resident frame caches it bare and a
  same-content same-extent re-cache keeps the entry's mask and table. Both
  statements match `session.rs:511-514`. The worker's resident show still
  calls `showResident` (`:909`), then `applyFileLut`, then the mask accept,
  then presents.
- **The integration.** The removed `cache_at` helper is byte-identical in body
  to the remaining one at `session.rs:4220`, so the F-324 tests exercise the
  same prefetch route as before.
- **The three documents.** `README.md:154-155` still describes prefetch as a
  wait for an in-flight frame, and `examples/folder-viewer/src/use.html:580`
  still says a prefetched frame is kept for later shows and never drawn. No
  sentence in `README.md`, `use.html` or `more.html` describes the mask or
  table state of a re-cache, so none is stale.
- **Prose and boundary.** No `unsafe`, no new `as` cast, no em-dash and no
  prose semicolon in the added Rust, the plan or the LLD edits.
  `prose_check.py` is clean over 2500 files and `cargo fmt --check` exits 0.
  No new trait, generic or `Box<dyn>`. No pixel crosses the boundary and
  nothing allocates in the render loop, because the carry's `Rc` clones are
  reference-count bumps.

## Limitations and handoff

- AC11, the folder viewer's resident-show browser case, was not run. No browser
  and no GPU were used.
- AC10's worker test was not run here. Pass 3's `36 of 36` worker tests and
  `clippy -D warnings` are receipts for the `ffe97ca9` plus F-324 tree, and
  F-323 landed with the full gate set on `c0b6c3a7`. The integration changed
  only the duplicate helper removal and the plan text, so those receipts are
  not invalidated for the code, but they are prior receipts, not this pass's.
- The AS_BUILT's "The feature profile on the final staged tree" and its
  "Corpus" line are unconfirmed here. `.claude/verify-ledger.json` is
  gitignored and absent from this worktree, so no record for the final staged
  tree can be asserted. `/verify` must run on the final staged tree before
  completion, and the entry is written in anticipation of it.
- The session trusts the caller's content id and extent. A caller that passes
  a content id whose bytes or channel count it does not name can reach an
  entry whose carried mask belongs to other pixels. This is the pre-existing
  content-id contract pass 3 recorded, not something F-324 introduces.
- The code doc at `image.rs:419-422` says the table is "held by reference
  count with the session". The viewport holds a deep clone, and the plan's
  `:166` says the table's `Rc` is the entry's own. The doc is pre-existing and
  outside this diff, and N2 covers the LLD wording.
- The P1 mutation fails 3 tests, not the 2 pass 4 reported, because the
  mask-arm axis swap also fails the pre-existing
  `a_mask_extent_that_only_swaps_the_axes_refuses`. That test is not one of
  the F-323 ten, and the extra failure strengthens the proof rather than
  weakening it.
- A clean bounded review of this material is not completion, design approval
  or sprint readiness. The final staged tree still needs `/verify` and the
  operator's AC11 if the folder viewer ever prefetches.

# REPORT

**Result**: 0 defects, 0 smells, 3 nitpicks. The pass-4 findings are resolved:
the plan header is approved, E17.18, S53.1, the test count is 134 and 38, the
line citations name `keep_voi_lut` at 985, the show restore at 1153-1156 and
`cache_frame` at 448-520, and the no-change wording now says no drawn bytes
change while the duplicate-key pressure counts the kept state. The integration
is behaviourally sound. The F-324 carry cannot attach a mask or table where
F-323's guards forbid it, because the only writers are the two guarded accept
arms and a carry that requires the same content id and both axes, and every
F-323 and F-324 test is shown load-bearing by mutation on this tree. The three
nitpicks are prose precision in the plan and the LLD, none blocks completion.

**Files I changed**: none tracked. I wrote this review at
`.claude/reviews/F-324-prefetch-carry-pass-5.md`, a new untracked file. I
created `/tmp/opencode/f324-p5`, `/tmp/opencode/p5-pristine`,
`/tmp/opencode/p5-mutate.py`, `/tmp/opencode/p5-target` and the run logs for
the copy, mutations and probes, and left them in `/tmp/opencode`. The worktree
`git status` still shows only the two pre-existing unstaged plan and AS_BUILT
edits, the untracked pass-4 review and this review, and the ignored
directories.

**Commands that prove it**:
- `git diff c0b6c3a7 | sha256sum` returned
  `c05bfbfc050a63c7255e53b9a163fe76935a11c4efe4824e930855623cf72bb2`, and
  `git rev-parse HEAD^{tree}` returned `53202d52...`, equal to `git write-tree`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324 cargo test -p
  ocelli-wasm -j 3 --lib` returned exit 0 with 134 passed and 0 failed.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f324 cargo test -p
  ocelli-cache -j 3` returned exit 0 with 38 lib, 24 bricks, 4 budget, 3
  content_id, 21 image_cache, 2 invariants, 10 shape, 13 telemetry and 0 doc
  tests passed.
- `python3 scripts/backlog_check.py` returned exit 0 with 347 F-IDs and 264
  done. `.venv/bin/python scripts/gen_sprint_plan.py --check` returned exit 0
  with 306 planned F-IDs and the sprint assignment and estimate agreeing.
  `python3 scripts/prose_check.py` returned exit 0 over 2500 files.
  `cargo fmt --all -- --check` returned exit 0.
- In `/tmp/opencode/f324-p5`, the baseline returned 134 passed. M4 returned 6
  failed, M5 10 wasm and 1 cache lib, M6 4 wasm and 2 cache integration, M1 2,
  M9 1, M11 2, P1 3, P3 1, P4 1 and P5 9, each naming the tests above.
- The duplicate-key probes printed `PROBE duplicate used_before=105
  used_after=105` and `PROBE duplicate-table used_before=112 used_after=112`
  with the carry, and `used_after=16` for both with the carry removed.
