# F-323 review, pass 4

**Reviewed**: the uncommitted worktree at `ffe97ca9`, branch `story/F-323`. Tracked diff: `crates/ocelli-wasm/src/session.rs` plus the five `docs/sprints/*` intake rows, `6 files changed, 475 insertions(+), 33 deletions(-)`, diff sha256 `3e202bcc1b1d5586077324b42a776f9b911a0a3971c6ecdc87ffc049b69ba846`, `session.rs` sha256 `6ee2c9bd...`, untracked plan `.claude/plans/F-323-design.md` sha256 `48d49b2a...`. The worktree was not modified by this pass. The same diff hash, stat and file hashes were observed before and after. The pre-fix, mutation and probe runs happened in a throwaway copy at `/tmp/opencode/f323-p4` with `CARGO_TARGET_DIR=/tmp/opencode/p4-target`, both deleted. I did not run `git stash`, `git checkout` or any destructive git command.
**Author / reviewer**: the author is the agent that produced the uncommitted change. This is an independent reviewer. Author identity cannot be established from the tree. This pass authored none of the reviewed material.
**Result**: 1 defect, 1 smell, 2 nitpicks.
**Pass line**: F-323, pass 4, 1 defect, 1 smell, 2 nitpicks.

## Acceptance challenged

- **AC1, AC2, AC5**: a prefetch C1 under the displayed key is not relabelled, the show for C0 is a stale removal returning 0, the displayed frame draws its own bytes. Rejects the key-only relabel.
- **AC3**: enable 0 after a prefetch leaves the replacement alone and drops stage 2's table.
- **AC7**: the mask arm's axes and extent are discriminated by `a_non_square_frame_is_charged_its_mask_beside_its_samples` and `a_mask_accept_leaves_same_content_other_extent_alone`. The VOI arm's parallel source construction is not (S1).
- **AC9**: the guard's content half is discriminated, the index half is not (N1).
- **AC10**: snapshot restore and wire-form mask disable over a prefetch replacement.
- **Question 2, legitimate callers**: `restore_snapshot` passes the bound triple only when it equals `displayed_identity` (`session.rs:1521-1526`), and enable 0 pre-checks `displays_identity` (`:889`, predicate `:692-703`). Both satisfy the new guard. The table still attaches on those paths, so no cache charge or drawn pixel changes.
- **Composition**: every write of a label, mask or table to a cached entry was traced. `cache_frame` (`:491`) and `cache_committed_frame` (`:666`) insert their own content and extent. The mask arm (`:832-835`) and `keep_voi_lut` (`:974-978`) are the only remove-then-insert-with-label pairs, both guarded by `is_resident` (`image.rs:934`). `show_resident`'s stale arm (`:1139`) and `release_frame` (`:1188`) only remove. `configure_stack`/`clear_selected_source` (`:415`, `:512`) clear the adopted payload. Mask disable uses the mask arm, VOI LUT disable uses `keep_voi_lut`. No missed route.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 123 passed |
| same with `--features video-worker` | worktree | now | exit 0, 283 passed |
| `cargo fmt --check` | worktree | now | exit 0 |
| `CARGO_TARGET_DIR=... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, 2488 files clean |
| `prose_check.scan` on the untracked plan | plan | now | 0 problems |
| `python3 scripts/backlog_check.py` | worktree | now | exit 0, 346 F-IDs |
| `python3 scripts/deviation_check.py` | worktree | now | exit 0, 39 deviations |
| copy, pre-fix bodies restored, full lib suite | `/tmp` copy | now | 116 passed, 7 failed: the five relabel tests panic "the replacement was relabelled as the displayed frame", the extent test 105 vs 16, the guard test 112 vs 16 |
| copy, axis swap in both predicates, full lib suite | `/tmp` copy | now | 122 passed, 1 failed: `a_non_square...` 32 vs 121 |
| copy, extent removed from `is_resident`, full lib suite | `/tmp` copy | now | 121 passed, 2 failed: `a_mask_accept_leaves_same_content_other_extent_alone` 105 vs 16, `residency_is_not_a_use` |
| copy, guard content half ignored, full lib suite | `/tmp` copy | now | 122 passed, 1 failed: guard test 112 vs 16 |
| copy, `keep_voi_lut` source transposed only, full lib suite | `/tmp` copy | now | **123 passed** (S1) |
| copy, probe: 2x4 resident frame, VOI LUT accept, current code | `/tmp` copy | now | passed, table charged, show restores it |
| copy, same probe under the transpose | `/tmp` copy | now | failed, `used 32 -> 32` (S1) |
| copy, pre-fix draw probe | `/tmp` copy | now | mask show `Ok(1)` drawn `[255,230,230,230]`, VOI show `Ok(1)` drawn `[20,20,20,20]` (N2) |
| copy, guard index half dropped, full lib suite | `/tmp` copy | now | **123 passed** (N1) |

## Defects

### D1, the plan says the displayed frame stays as it is, which is false

**Where**: `.claude/plans/F-323-design.md:97-98`.
**What**: "The accept leaves the key's occupant untouched, creates no entry, and the displayed frame stays as it is." The mask accept applies the accepted mask to the raster (`session.rs:817-821`) and the VOI LUT accept installs the table in stage 2 (`:916`). The displayed frame therefore does not stay as it is: its drawn bytes change.
**Why it is wrong**: `/microscope` severity table, a claim in prose that is false. The plan contradicts itself at `:176` ("mask applies to the displayed frame"), `:177` ("the table installs on stage 2 for the displayed frame") and AC4 at `:219` ("The displayed frame still draws its own committed samples through its own mask or table"). The tests assert the post-accept bytes: `masked[0] == 255` and `[10, 10, 20, 10]`.
**Evidence**: the mask replacement test (`session.rs:5275`) and the VOI replacement test (`:6301`) both pass on the current tree and assert the changed bytes, the pre-fix probe shows the accept itself changes the draw, not the show.
**Scope and regression**: plan only, no code or pixels. The sentence could mislead an implementer into thinking the accept must not apply the mask or table when the cache entry is a replacement, which would drop the displayed frame's presentation state, the very thing AC4 rejects. Smallest fix: "the accept leaves the key's occupant untouched and creates no entry, while still applying the mask or table to the displayed frame, the cache charge and the entry stay as they were."

## Smells

### S1, the VOI LUT arm's extent predicate is unexercised, so pass-1 S1 is only half resolved

**Where**: `crates/ocelli-wasm/src/session.rs:965-969` (`keep_voi_lut`'s `CommittedSource`), plan AC2 at `.claude/plans/F-323-design.md:217` and AC7 at `:222`, mutation instruction at `:318`.
**What**: every VOI LUT test uses a 2x2 displayed frame and a 2x2 replacement, so `columns` and `rows` are equal and a transposed source is indistinguishable. The mask arm's extent is covered by `a_non_square_frame_is_charged_its_mask_beside_its_samples` and `a_mask_accept_leaves_same_content_other_extent_alone`, the `keep_voi_lut` arm's parallel construction has no equivalent. Transposing only `keep_voi_lut`'s source (`columns: displayed.rows, rows: displayed.columns`) leaves the whole lib suite green: 123 passed.
**Failure scenario**: a non-square displayed frame (e.g. 2 by 4) with a resident 2 by 4 entry. A transposed source makes `is_resident` false, so the table is not attached to the cache entry. A later `show_resident` of the displayed frame restores no table and draws windowed instead of through it, the wrong pixel this story exists to prevent. My probe reproduces it: on the current code the 2 by 4 VOI accept charges the table and the show restores it, under the transpose `used` stays 32 and the show loses the table.
**Why it is wrong**: `/microscope` section 2 ("A test that passes both ways ... will be counted as coverage forever") and the composition rule ("Tests for one entry point do not prove another, even when both share a constructor"). Pass-1 S1 named both arms (`:826-830` and `:960-964`), the remediation added mask tests only, so the `keep_voi_lut` half remains.
**Evidence**: the transpose run above (123 passed), the probe pair above, and `grep` showing every `accept_voi`/`commit_at` in the VOI tests is 2 by 2.
**Scope and regression**: no shipped test catches the transposed `keep_voi_lut` source. Smallest regression: a 2 by 4 resident frame with a VOI LUT accept asserting the table charges (or a later show draws through it), or a same-content other-extent VOI replacement test mirroring the mask one.

## Nitpicks

- **N1**: the guard's index half is unexercised. `crates/ocelli-wasm/src/session.rs:956-961` checks `shown.index == index && shown.content == content`, the named test `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` exercises only the content half. Dropping `shown.index == index` leaves 123 passed. The guard's index half is correct today, no test distinguishes its removal.
- **N2**: `.claude/plans/F-323-design.md:125-126` says the pre-fix show "returns `Ok(1)` and the draw reads 200". The stored samples are 200, but the drawn bytes are `[255,230,230,230]` for the mask route and `[20,20,20,20]` for the VOI route (my probe). The Problem paragraph at `:116` says "draws the replacement's samples", which is accurate. Smallest fix: "the stored samples are 200 and the draw is the replacement's".

## Verified clean

- Pass-1 findings re-proven closed: D1 (`public-api.md:126-128` described correctly, "promotion draft" gone), S2 (enable-0 replacement test goes red on the pre-fix body), N1-N5 (quote ranges, `use.html:440`/`:444`, stale-entry wording, post-accept bytes, enable-0 separation).
- Pass-2 findings re-proven closed: D1 (the plan names all eight tests), S1's guard content half (the guard test goes red when the content half is ignored), N1-N4 (HLD section 31, exact feature commands, the `accept_voi_lut` doc qualifier, the snapshot-restore and mask-disable tests).
- Pass-3 findings re-proven closed: D1 (the `configure_stack` row now matches `a_stack_change_keeps_the_cache_and_the_epoch_gates_it`), N1 (`show_resident:1070`, `frame_resident:1030`), N2 ("goes red on the charge"), N3 ("content id, extent and charge").
- The two relabel tests, the VOI disable test, the snapshot restore test and the mask disable test fail on `ffe97ca9` for the stated reason, the extent test fails on the pre-fix charge, the non-square test passes on `ffe97ca9` and fails under the axis swap, the guard test fails under the content-half mutation.
- Question 2: no legitimate caller silently loses an attach. `restore_snapshot`'s bound triple equals `displayed_identity`, enable 0 pre-checks `displays_identity`. No charge or drawn pixel changes on either legitimate path.
- Every write route was traced (mask accept, keep_voi_lut, cache_frame, cache_committed_frame, show_resident stale removal, release_frame/release_series, configure_stack/clear_selected_source, mask disable, VOI LUT disable, restore_snapshot). No route writes presentation state onto an entry chosen by key alone.
- The plan has all three tier rows, the fixture-not-applicable reason citing PS3.3 C.9.2 and C.11.2, parity "none", "Deviations: None", and both LLD and user-docs impact sections. The normative quotations are verbatim at `docs/hld/06-memory-and-cache.md:20`, `docs/hld/17-cache-and-allocation.md:33` and `:39`, `docs/hld/26-differentiating-capabilities.md:80` (section 31), `docs/lld/cache.md:522-524` and `:548-555`, `docs/lld/public-api.md:126-128`, `docs/lld/viewport.md:326-329`, `docs/hld/22-testing-and-tolerance.md:50`, `docs/hld/24-agent-code-standards.md:47-48` and `:60`, `CLAUDE.md:20-21`, and the allocation notes.
- No `unsafe`, no new `as` cast, no em-dash or prose semicolon in the added comments or the plan. `prose_check` is clean over 2488 files and the untracked plan scans with 0 problems.
- The intake rows match F-322's convention, the sprint count is 2 stories, 4 weeks, `backlog_check` and `deviation_check` pass. `README.md:149`, `use.html:440`/`:444` and `more.html` are consistent with the restored behaviour.
- The out-of-scope section states the adjacent gap accurately: `cache_frame` inserts a fresh `CommittedFrame` at `session.rs:490-491` with no mask or table, a repeated identical accept or enable-1 accept returns before the cache arm, and a later show restores nothing. It is present at `ffe97ca9` and is not a regression from F-323.

## Limitations and handoff

- No GPU, oracle, wasm32 target, browser or the other feature builds. I ran the default lib suite and the `video-worker` lib suite only.
- The out-of-scope gap has no F-ID yet. The plan says "Filed separately", but `docs/sprints/allocation.json` carries no new row for it. Recommend filing it with the options the plan names.
- D1 and S1 need remediation: a one-sentence plan correction, and a non-square or same-content-other-extent VOI LUT test. After both, a fresh independent pass on the changed plan and the new test.
- This is a bounded review of the changed material, not completion or sprint readiness.
- I did not write `.claude/reviews/F-323-...` because this task is read-only and forbids tracked edits, the report is here.

# REPORT

**Result**: 1 defect (D1, plan `:97-98` says the displayed frame stays as it is, which is false, the accept applies the mask or table), 1 smell (S1, the `keep_voi_lut` arm's extent predicate is unexercised, a transposed source ships green, and pass-1 S1 is only half resolved), 2 nitpicks (N1 the guard's index half is unexercised, N2 the reproducer's "the draw reads 200" is not the drawn byte). The code fix itself is complete and correct on every write route I traced, and the guard's legitimate callers still attach. The pass is not clean because of the plan's false sentence and the VOI arm's missing extent test.

**Files I changed**: none tracked. I created `/tmp/opencode/f323-p4` and `/tmp/opencode/p4-target` for the pre-fix, mutation and probe runs, then deleted both. I did not write `.claude/reviews/F-323-...` because the task forbids tracked edits. The worktree is unchanged.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git status --porcelain && git diff --stat && git diff | sha256sum` before and after. Both show the same six modified files, `6 files changed, 475 insertions(+), 33 deletions(-)`, and diff sha256 `3e202bcc1b1d5586077324b42a776f9b911a0a3971c6ecdc87ffc049b69ba846`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro4-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 123 passed.
- `... --features video-worker` returned exit 0 with 283 passed.
- `cargo fmt --check` returned exit 0. `... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0.
- `python3 scripts/prose_check.py` returned exit 0 over 2488 files. `prose_check.scan` on the untracked plan returned 0 problems. `backlog_check` and `deviation_check` returned exit 0.
- The copy's pre-fix run returned 116 passed and 7 failed, the axis swap returned 1 failed, the extent removal returned 2 failed, the guard-content mutation returned 1 failed, the `keep_voi_lut` transpose returned 123 passed, the 2 by 4 VOI probe passed on the current code and failed under the transpose (`used 32 -> 32`), the pre-fix draw probe returned `[255,230,230,230]` and `[20,20,20,20]`, dropping the guard's index half returned 123 passed. The copy and its target directory are deleted.
