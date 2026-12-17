# F-324 review, pass 4

**Reviewed**: the integrated tree at `1acee97c` on `story/F-324`, whose parent
`c0b6c3a7` is the landed F-323. Range `git diff c0b6c3a7 1acee97c`, 17 files,
1340 insertions and 42 deletions, which is the F-323 change plus the F-324
material. The integration itself is `git diff 8f2f3755 1acee97c`, and there the
only F-324 code change is the removal of a duplicate `cache_at` test helper.
The index tree is `53202d525120a9c9925c648c77a44dee75dd2ebb`, equal to
`HEAD^{tree}`, and `git status --porcelain` shows only the untracked `.venv`,
`node_modules` and `tools/bench/node_modules`, so no tracked change is unstaged.
**Author / reviewer**: the author is the agent that produced `1acee97c`. This
pass is an independent reviewer and authored none of the reviewed material, the
plan, the pass-1 to pass-3 reviews or the integration. Author identity cannot be
established from the tree.
**Result**: 1 defect, 0 smells, 3 nitpicks.

Environment: native Linux, no GPU and no browser,
`CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f324`, `-j 3`. Every
throwaway copy and mutation ran in `/tmp/opencode/f324-p4` with
`CARGO_TARGET_DIR=/tmp/opencode/p4-target`. No tracked file was edited.

## Acceptance challenged

- **F-323's residency guards against F-324's carry, the question this pass
  exists for.** A carried mask or table cannot attach where F-323 says it must
  not. The only writers of an entry's mask or table are the guarded mask arm
  (`crates/ocelli-wasm/src/session.rs:849-866`), the guarded `keep_voi_lut`
  (`:985-1011`) and the carry (`:511-514`). The carry matches the same content
  id and both axes (`crates/ocelli-cache/src/image.rs:916-920`), and the two
  accept arms attach only to the entry that answers for the displayed content
  and extent. Inductively an entry's mask and table therefore belong to the
  content id and extent it holds, so the carry cannot cross an identity. A
  prefetched replacement of another content or extent is still left alone by
  the accepts, and the carry gives it nothing.
- **F-323's ten tests are not vacuous on this tree.** Restoring both pre-fix
  bodies fails 9 of the 10 (P5). Swapping both arms' axes fails 2 (P1). Ignoring
  the guard's content half fails 1 (P3), ignoring its index half fails 1 (P4).
  Removing the shared predicate's content half fails 6 of them (M5), removing
  its extent half fails 2 (M6). The one test that no mutation moves is the
  unchanged `an_identical_reaccept_does_not_charge_twice`, whose mutation is the
  pass-3 M10 receipt, not this pass.
- **F-324's tests are not vacuous either.** Removing the carry fails 6 (M4). A
  `get`-based preserve fails the displaces and refused tests (M1). The carry on
  the commit path fails the AC8 extension (M9). A displayed-index-only carry
  fails AC6 and AC12 (M11).
- **The charge and the event contract.** A same-content same-extent re-cache
  re-admits the same bytes, emits one `Displaced` carrying the old entry's
  bytes, evicts nothing and refuses nothing. AC4's budget of exactly 121
  rejects a doubled mask charge, and the refused insert leaves the resident
  entry and its charge in place because `would_admit` runs before the previous
  value is removed (`crates/ocelli-cache/src/lru.rs:181-189`).
- **The integration's one code change.** The removed helper is byte-identical in
  body to the remaining `cache_at` (`session.rs:4214-4245`), so no test changed
  meaning. One `fn cache_at` remains in the file.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f324 cargo test -p ocelli-wasm -j 3 --lib` | worktree, `1acee97c` | executed now | exit 0, `134 passed; 0 failed` |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f324 cargo test -p ocelli-cache -j 3` | worktree | executed now | exit 0, 38 lib, 24 bricks, 4 budget, 3 content_id, 21 image_cache, 2 invariants, 10 shape, 13 telemetry, 0 doc, all passed |
| `cargo test -p ocelli-wasm -j 3 --lib --no-default-features --features video-worker` | copy, `1acee97c` | executed now | exit 0, `290 passed`, no warning line |
| `cargo fmt --all -- --check` | worktree | executed now | exit 0 |
| `python3 scripts/backlog_check.py` | worktree | executed now | exit 0, `OK: 347 F-IDs, 264 done, 5 hooks scheduled in Phase 1, 2 import defects declared` |
| `.venv/bin/python scripts/gen_sprint_plan.py --check` | worktree | executed now | exit 0, `OK: 306 planned F-IDs, sprint assignment and estimate agree, 23 milestone summary line(s) and 83 goal line(s) match the allocation` |
| `python3 scripts/prose_check.py` | worktree | executed now | exit 0, `OK: voice rules clean over 2500 file(s)` |
| copy baseline | `1acee97c` in `/tmp/opencode/f324-p4` | executed now | exit 0, `134 passed` |
| M4, carry removed | copy, `session.rs` | executed now | exit 101, `128 passed; 6 failed`: AC1, AC2, AC4, AC5, AC6, AC12 |
| M5, content comparison removed from `committed_answers` | copy, `image.rs` | executed now | exit 101, `124 passed; 10 failed`: the six F-323 replacement and guard tests, AC3, `displaced_and_released_frames_are_not_counted_as_evictions`, `show_resident_displays_and_stale_refuses`, `residency_is_not_a_use` |
| M6, extent comparison removed | copy, `image.rs` | executed now | exit 101, `130 passed; 4 failed`: the two F-323 extent tests, AC3, `residency_is_not_a_use` |
| M1, `get`-based preserve | copy | executed now | exit 101, `132 passed; 2 failed`: the refused re-cache and the displaces test |
| M9, the carry on `cache_committed_frame` | copy | executed now | exit 101, `133 passed; 1 failed`: `an_omitted_mask_leaves_the_newly_committed_frame_unmasked` |
| M11, the carry only for the displayed index | copy | executed now | exit 101, `132 passed; 2 failed`: AC6, AC12 |
| P1, both accept arms' axes swapped | copy | executed now | exit 101, `132 passed; 2 failed`: the non-square mask charge and the transposed VOI extent |
| P3, `keep_voi_lut`'s content half ignored | copy | executed now | exit 101, `133 passed; 1 failed`: the guard content test |
| P4, `keep_voi_lut`'s index half ignored | copy | executed now | exit 101, `133 passed; 1 failed`: the guard index test |
| P5, both pre-fix accept bodies restored | copy | executed now | exit 101, `125 passed; 9 failed`: the nine F-323 tests the plan names |
| duplicate-key probe, `cached_session(&[key(5, 0), key(5, 0)])` | copy, probe appended | executed now | with the fix `PROBE duplicate used_after=105`, with the carry removed `PROBE duplicate used_after=16` |

## Defects

### D1, the plan header contradicts the ledger and the plan's own resolution

**Where**: `.claude/plans/F-324-design.md:3-5`, against
`docs/sprints/allocation.json:7024-7041`, `docs/sprints/BACKLOG.md:511`,
`docs/sprints/CURRENT_SPRINT.md:12`, `docs/sprints/SPRINT_PLAN.md:905`,
`docs/sprints/AS_BUILT.md:9571` and `.claude/plans/F-324-design.md:272`.

**What**: the plan header says `**Status**: draft`, `**Epic ref**: E17.8` and
`**Sprint**: S54`. Every ledger row says E17.18, S53.1, done, and the plan's own
resolved open questions at `:272` say "F-324 in S53.1, after F-323". E17.8 is
not this story's EID. It is the EID in the allocation entry's `depends_eids`
list, copied into the epic field.

**Why it is wrong**: `/complete-feature` step 7 requires reconciling allocation,
backlog, current sprint, tracker, AS_BUILT, plans, LLD and acceptance evidence.
F-323's landed plan is `**Status**: approved`, `**Epic ref**: E17.17`,
`**Sprint**: S53.1`, so the convention is settled and F-324 is the outlier.

**Evidence**: `head -5 .claude/plans/F-324-design.md` gives draft, E17.8, S54.
`python3 -c` over `allocation.json` gives `{'fid': 'F-324', 'eid': 'E17.18',
'sprint': 'S53.1', 'depends_eids': ['E17.8'], 'depends_fids': ['F-301']}`.
`head -5 .claude/plans/F-323-design.md` gives approved, E17.17, S53.1.

**Scope and regression**: documentation only, no code or gate reads the plan
header, so no test changes. The smallest fix is `approved`, `E17.18`, `S53.1`.
A reader or the next intake otherwise sees a completed story as an S54 draft
under the wrong epic.

## Smells

None.

## Nitpicks

### N1, the plan's current-tree test count is stale

**Where**: `.claude/plans/F-324-design.md:192`, "On this tree the suite is 124
passed and `ocelli-cache` is 38 lib tests".
**What**: on this tree the wasm lib suite is `134 passed` and `ocelli-cache` is
38 lib tests. The F-323 integration added ten session tests. This re-opens the
figure pass 2's N2 had corrected to 124.
**Why it is a nitpick**: the sentence is an evidence receipt, not a behaviour
claim, and the code and the suite are green. The fix is 134, or deleting the
"On this tree" clause.
**Evidence**: `cargo test -p ocelli-wasm -j 3 --lib` returned `134 passed`, and
`cargo test -p ocelli-cache -j 3` returned `38 passed` for the lib target.

### N2, the plan's post-change line citations are stale after the integration

**Where**: `.claude/plans/F-324-design.md:46`, "`keep_voi_lut` at `952-957` ...
the show restore at `1098-1106`".
**What**: on this tree `keep_voi_lut` starts at
`crates/ocelli-wasm/src/session.rs:985` and the show restore is at `:1153-1156`.
Lines 952-957 are `install_voi_lut`'s doc and 1098-1106 are `show_resident`'s
doc. Unlike pass 3's N1, the cited regions do not contain the constructs.
**Why it is a nitpick**: documentation only. A reader following the numbers
finds a different function, which is worse than a nearby line, but no code or
gate depends on it. The smallest fix is to update both numbers or delete the
sentence.
**Evidence**: `grep -n "fn keep_voi_lut\|fn show_resident\|fn install_voi_lut"
crates/ocelli-wasm/src/session.rs` gives 985, 1100 and 955, and `grep -n
"mask_shared()\|voi_lut_shared()"` gives the show restore at 1153-1156.

### N3, "no user-visible behaviour changes today" is narrower than the evidence

**Where**: `docs/sprints/AS_BUILT.md:9605-9607` and
`.claude/plans/F-324-design.md:265`.
**What**: on the duplicate-key route the AS_BUILT's own note identifies, a
same-content re-cache now keeps the mask charge, so `frame_cache_pressure().used`
is 105 with the fix and 16 without. The drawn bytes are unchanged because the
shipped worker re-accepts its kept wires, so the claim is true for the screen and
false for the pressure reading and eviction order that `cache.pressure` and
`request_frame_pressure` expose.
**Why it is a nitpick**: the visible output is unchanged, and the plan's `:99`
already records the duplicate-key undercount. The smallest fix is "no drawn
bytes change today".
**Evidence**: the duplicate-key probe above, `PROBE duplicate used_after=105`
against `PROBE duplicate used_after=16` with the carry removed.

## Verified clean

- **The carry, `crates/ocelli-wasm/src/session.rs:499-515`.** It runs after the
  ticket, length, viewport, epoch, stack-key, shape and zero-budget checks, so a
  refused frame never peeks. It reads through `peek`, so it moves no recency and
  removes no mismatched entry. It sets only the new value's mask and table
  handles. It leaves `adopted_payload`, `self.mask`, `mask_enabled`, the
  installed table, the raster, the generation, the selection and the readback
  untouched, which AC12 and mutations M2 and M3 pin.
- **The one predicate, `crates/ocelli-cache/src/image.rs:916-920`.** `get`
  (`:924-934`), `peek` (`:943-947`) and `is_resident` (`:956-958`) share
  `committed_answers`, which compares the content id, columns and rows exactly.
  `is_resident` is `peek(...).is_some()`, so the accept arms and the carry cannot
  diverge. `peek` reads `Lru::peek` (`crates/ocelli-cache/src/lru.rs:279-281`),
  which does not tick.
- **F-323's guards, `session.rs:849-866` and `:985-1011`.** The mask arm builds
  the source from the adopted payload and calls `is_resident` before the remove.
  `keep_voi_lut` filters the adopted payload on index and content, takes the
  extent from it, and calls `is_resident` before the remove. The pre-fix bodies
  fail 9 of 10 F-323 tests, the axis swap fails 2, and each guard half fails 1.
- **No cross-identity carry.** The only mask writer is the mask arm, and the only
  table writers are `keep_voi_lut` and the carry. The carry requires the same
  content id and both axes, and the accept arms require the displayed content and
  extent, so an entry's presentation state always belongs to its own content id
  and extent. A mask accepted for a non-square frame is charged to that frame
  only (the F-323 non-square test), and a same-content transposed extent takes
  neither (the F-323 transposed test).
- **The charge, `image.rs:513-529`.** The sample count times 4, plus the mask's
  `heap_bytes` and descriptor and one `Rc` holding, plus the table's entry bytes
  and descriptor and one holding, all saturating. The carry clones the resident
  entry's handles, the insert displaces and releases the old entry, and the new
  entry charges the same bytes. Observed 105, 121 and 217 in the passing tests,
  and 112 for the one-table fixture. No double charge and no undercharge.
- **Events and eviction.** A same-content same-extent re-cache emits one
  `Displaced` whose payload is the old entry's bytes, evicts nothing, refuses
  nothing and leaves `used` and the band unchanged. A refused insert changes
  nothing (`lru.rs:181-189`), and the refused test keeps `used` 105, the entry
  resident and its mask attached. `note_counters` ignores a displacement.
- **The LLD edits against the code.** `docs/lld/cache.md:524-528` names `peek`,
  the shared `committed_answers` predicate and `is_resident` through `peek`,
  matching `image.rs:916-920`, `:943-947` and `:956-958`. `cache.md:533-539`
  names the samples, mask and table and the three-part charge, matching
  `image.rs:410-423` and `:513-529`. `cache.md:546-552` names `cache_frame` as a
  filler and the carry, and says a full commit carries nothing over, matching
  `session.rs:511-515` and the bare insert at `:682-694`. `cache.md:558-559`
  matches `image.rs:956-958` and `lru.rs:279-281`. `docs/lld/public-api.md:850`
  and `docs/lld/viewport.md:701` match `session.rs:511-514`.
- **The ledger.** `backlog_check` reports 347 F-IDs and 264 done, and
  `gen_sprint_plan.py --check` reports the sprint assignment, estimate, 23
  milestone lines and 83 goal lines agree. The F-324 rows agree with each other:
  E17.18, S53.1, Rust, 1w, milestone M23, depends on E17.8 and F-301, done on
  2026-12-16, and the sprint summary is 3 stories and 5 engineer-weeks.
- **The AS_BUILT entry against the tests.** Every test it names exists:
  `an_omitted_mask_leaves_the_newly_committed_frame_unmasked`
  (`session.rs:5699`), the nine F-324 session tests (`:6935`, `:6958`, `:6981`,
  `:7043`, `:7074`, `:7156`, `:7207`, `:7257`, `:7309`) and the two cache tests
  (`image.rs:1147`, `:1175`). The AC8 extension covers both the mask and the
  table variant. The claims about the carry, `peek`, the shared predicate, the
  bare commit, the mutation proofs, the fixture provenance, the tier row and the
  LLD files are true.
- **The integration diff, `8f2f3755` to `1acee97c`.** The only F-324 code change
  is the removed duplicate helper. The remaining `cache_at` body is identical, so
  the F-324 tests exercise the same prefetch route as before. The plan change is
  the resolved open questions only, and those are true against the ledger.
- **The worker comments.** `packages/core/src/stack-render.worker.ts:63`,
  `:913-917` and `packages/core/src/stack-render.worker.test.ts:407-410` now say
  a first prefetch of a non-resident frame caches it bare and a same-content
  same-extent re-cache keeps the entry's mask and table. Both statements match
  `session.rs:511-514`. The worker's resident show still calls `show_resident`,
  then `applyFileLut`, then the mask accept, then `presentFrame`.
- **Prose and boundary.** No `unsafe`, no new `as` cast, no em-dash and no prose
  semicolon in the added Rust, the plan or the LLD edits. `prose_check.py` is
  clean over 2500 files and `cargo fmt --check` exits 0. No new trait, generic or
  `Box<dyn>`. No pixel crosses the boundary and nothing allocates in the render
  loop, because the carry's `Rc` clones are reference-count bumps.

## Limitations and handoff

- AC11, the folder viewer's resident-show browser case, was not run. No browser
  and no GPU were used.
- The AS_BUILT's "The feature profile on the final staged tree" is unconfirmed
  here. `.claude/verify-ledger.json` does not exist in this worktree, so no
  record for tree `53202d52` can be asserted. `/verify` must run on the final
  staged tree before completion, and the entry is written in anticipation of it.
- The LLD's "each one shared `Rc` holding" (`docs/lld/cache.md:534`) is accurate
  for the mask, which the session and the raster also hold, but not for the
  table, whose `Rc` is created at `session.rs:938-941` and held by the entry
  alone at `:1007`. The charge formula counts one holding each, so the charge is
  correct. The pre-existing "held by reference count with the session" wording
  at `image.rs:419-422` has the same inaccuracy and is not part of this diff.
- I did not run the npm or vitest suite, clippy, or the feature builds other than
  `video-worker`. Pass 3's `36 of 36` worker tests and `clippy -D warnings` are
  receipts for the `ffe97ca9` plus F-324 tree, and F-323 landed with the full gate
  set on `c0b6c3a7`. The integration changed only the duplicate helper removal
  and the plan text, so those receipts are not invalidated for the code, but they
  are prior receipts, not this pass's.
- The session trusts the caller's content id and extent. A caller that passes a
  content id whose bytes or channel count it does not name can reach an entry
  whose carried mask belongs to other pixels. This is the pre-existing content-id
  contract pass 3 recorded, not something F-324 introduces.
- A clean bounded review of this material is not completion, design approval or
  sprint readiness. The D1 plan-header fix needs a fresh review of the changed
  plan text before the final staged tree is verified.

# REPORT

**Result**: 1 defect, 0 smells, 3 nitpicks. The integration is behaviourally
sound. The F-324 carry cannot attach a mask or table where F-323's guards forbid
it, because the only writers are the two guarded accept arms and a carry that
requires the same content id and both axes, and both stories' tests are shown
load-bearing by mutation on this tree. The one defect is documentation
consistency: the F-324 plan header still says draft, E17.8 and S54 while every
ledger row says E17.18, S53.1 and done, and the plan's own resolved open
questions say S53.1.

**Files I changed**: none tracked. I wrote this review at
`.claude/reviews/F-324-prefetch-carry-pass-4.md` (a new untracked file). I created
`/tmp/opencode/f324-p4`, `/tmp/opencode/p4-pristine`, `/tmp/opencode/mutate.py`
and `/tmp/opencode/p4-target` for the copy, mutations and probes, and deleted all
four after the runs. The worktree `git status` shows the three pre-existing
untracked directories plus this review file, which is the deliverable.

**Commands that prove it**:
- `git rev-parse HEAD^{tree}` returned `53202d525120a9c9925c648c77a44dee75dd2ebb`,
  equal to `git write-tree`, and `git status --porcelain=v1` showed only `.venv`,
  `node_modules` and `tools/bench/node_modules`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f324 cargo test -p
  ocelli-wasm -j 3 --lib` returned exit 0 with `134 passed, 0 failed`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f324 cargo test -p
  ocelli-cache -j 3` returned exit 0 with 38 lib, 24 bricks, 4 budget, 3
  content_id, 21 image_cache, 2 invariants, 10 shape, 13 telemetry and 0 doc
  tests passed.
- `python3 scripts/backlog_check.py` returned exit 0 with 347 F-IDs and 264 done.
  `.venv/bin/python scripts/gen_sprint_plan.py --check` returned exit 0 with 306
  planned F-IDs and the sprint assignment and estimate agreeing.
  `python3 scripts/prose_check.py` returned exit 0 over 2500 files.
  `cargo fmt --all -- --check` returned exit 0.
- In the copy, the baseline returned 134 passed. M4 returned 6 failed, M5 10,
  M6 4, M1 2, M9 1, M11 2, P1 2, P3 1, P4 1 and P5 9, each naming the tests
  above. The `video-worker` build returned `290 passed`.
- The duplicate-key probe printed `PROBE duplicate used_after=105` with the fix
  and `PROBE duplicate used_after=16` with the carry removed.
