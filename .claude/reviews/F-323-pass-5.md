# F-323 review, pass 5

**Reviewed**: the uncommitted worktree at `ffe97ca9`, branch `story/F-323`. Tracked diff: `crates/ocelli-wasm/src/session.rs` plus the five `docs/sprints/*` intake rows, `6 files changed, 570 insertions(+), 33 deletions(-)`, diff sha256 `7d372fafe49b03b8add86d0820dc9dfeb3f009357ba5b5f900143cb52a8e2d3c`, `session.rs` sha256 `a8bc49e7...`, untracked plan `.claude/plans/F-323-design.md` sha256 `0be6bdf9...`. The worktree was not modified by this pass, the same diff hash, stat and file hashes were observed before and after. All pre-fix, mutation and probe runs happened in a throwaway copy at `/tmp/opencode/f323-p5` with `CARGO_TARGET_DIR=/tmp/opencode/p5-target`, both deleted. No `git stash`, `git checkout` or destructive git command was run.
**Author / reviewer**: the author is the agent that produced the uncommitted change. This is an independent reviewer. Author identity cannot be established from the tree. This pass authored none of the reviewed material.
**Result**: 1 defect, 0 smells, 1 nitpick.
**Pass line**: F-323, pass 5, 1 defect, 0 smells, 1 nitpick.

## Acceptance challenged

- **Pass-4 D1** (plan `:97-98`): the plan now says the accept "leaves the key's occupant untouched and creates no entry, while still applying the mask or table to the displayed frame" (`:97-99`). Verified against `session.rs:817` (`apply_mask_to_raster` before the cache arm at `:825`) and `:916` (`install_voi_lut` before `keep_voi_lut` at `:917`). Resolved.
- **Pass-4 S1** (`keep_voi_lut` extent predicate): the new `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` (`session.rs:6426`) exists and goes red under the transpose (128 vs 32). Resolved in code. The plan does not name it (D1).
- **Pass-4 N1** (guard index half): the new `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` (`session.rs:6473`) exists and goes red when the index half is dropped (128 vs 32). Resolved in code. The plan does not name it (D1).
- **Pass-4 N2** (reproducer wording): plan `:126-129` now says the show draws the replacement's samples, names the stored samples as 200, and names the bytes the shipped tests assert (`255` on the overlay bit and `[10, 10, 20, 10]` through the table). Resolved.
- **Question 1, every write route**: only the mask arm (`session.rs:832-835`) and `keep_voi_lut` (`:974-978`) do remove-then-insert with a label, mask or table, both gate on `ImageCache::is_resident` (`crates/ocelli-cache/src/image.rs:934`). `cache_frame` (`:491`) and `cache_committed_frame` (`:666`) insert their own content and extent. `show_resident`'s stale arm (`:1139`), `release_frame` (`:1190`), `release_series`, `configure_stack`/`clear_selected_source` (`:415`, `:513`) never relabel. Mask disable uses the mask arm, VOI LUT disable uses `keep_voi_lut`, restore_snapshot uses `keep_voi_lut`. No missed route.
- **Question 2, legitimate callers**: none silently loses an attach. `accept_voi_lut` checks `displays_identity` first (`:889`, predicate `:692-703`), `restore_snapshot` passes a bound triple only when it equals `displayed_identity` (`:1521-1523`) and the kept path calls `keep_voi_lut` at `:1537` with matching index/content. The enable 0 path also passes. No cache charge or drawn pixel changes on either path.
- **Question 3, tests fail for the stated reason**: the two relabel tests fail on `ffe97ca9`, the same-content extent and guard-content tests fail on `ffe97ca9`, the non-square test passes on `ffe97ca9` (its red is the axis swap, which I ran), the two pass-4 tests fail on `ffe97ca9`. Details in the Evidence table.
- **Out-of-scope gap**: the plan states it accurately. `cache_frame` inserts a fresh `CommittedFrame` at `session.rs:490-491` whose `mask` and `voi_lut` are `None` (`image.rs:435-436`), a repeated identical accept or enable-1 accept returns before the cache arm, a later show restores nothing and draws unmasked/windowed. Present at `ffe97ca9`, not a regression from F-323.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 125 passed |
| same with `--features video-worker` | worktree | now | exit 0, 285 passed |
| `cargo fmt --all -- --check` | worktree | now | exit 0 |
| `... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, 2488 files clean |
| `prose_check.scan` on the untracked plan | plan | now | 0 problems |
| `python3 scripts/backlog_check.py` | worktree | now | exit 0, 346 F-IDs |
| `python3 scripts/deviation_check.py` | worktree | now | exit 0, 39 deviations |
| copy, base run | `/tmp` copy | now | exit 0, 125 passed |
| copy, pre-fix bodies restored (new tests kept), full lib suite | `/tmp` copy | now | 116 passed, 9 failed: mask relabel, same-content extent 105 vs 16, mask disable relabel, snapshot relabel, VOI transposed 128 vs 32, VOI relabel, VOI disable relabel, guard content 112 vs 16, guard index 128 vs 32 |
| copy, axes swapped in both predicates, full lib suite | `/tmp` copy | now | 123 passed, 2 failed: non-square 32 vs 121, VOI transposed 128 vs 32 |
| copy, extent removed from `is_resident`, full lib suite | `/tmp` copy | now | 122 passed, 3 failed: same-content extent 105 vs 16, VOI transposed 128 vs 32, `residency_is_not_a_use` |
| copy, guard content half ignored, full lib suite | `/tmp` copy | now | 124 passed, 1 failed: guard content 112 vs 16 |
| copy, guard index half dropped, full lib suite | `/tmp` copy | now | 124 passed, 1 failed: guard index 128 vs 32 |
| copy, `keep_voi_lut` source transposed only, full lib suite | `/tmp` copy | now | 124 passed, 1 failed: VOI transposed 128 vs 32 |
| copy, probe: repeated enable 0 with no item installed, then budget shrink to 16 | `/tmp` copy | now | `PROBE index0=true index1=false`, the enable 0 moved the displayed entry to most recently used |
| `git diff | sha256sum` before and after | worktree | now | both `7d372fafe49b03b8add86d0820dc9dfeb3f009357ba5b5f900143cb52a8e2d3c` |

## Defects

### D1, the plan's test inventory is stale: it says eight tests, the tree has ten

**Where**: `.claude/plans/F-323-design.md:137` ("the eight session tests that pin them"), the list at `:138-145`, `:272` ("The eight tests live in that file's test module"), the list at `:273-280`, the Tests table at `:344-354` (eight rows), the focused checks at `:290-297` (eight commands), AC7 at `:226`, AC9 at `:228`, the mutation proof at `:321-329`.
**What**: the plan names eight tests and omits the two added by the pass-4 remediation: `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` (`crates/ocelli-wasm/src/session.rs:6426`) and `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` (`:6473`). AC7 cites only the mask axes/extent tests for "the predicate is by content id and both axes", not the VOI arm's transposed test. AC9 cites only the content-half guard test, not the index-half test. The mutation proof names neither the VOI transposed test nor the index-half mutation.
**Why it is wrong**: `/microscope` severity table, a claim in prose that is false: there are ten tests that pin the change, not eight. `/design` requires every acceptance claim to have a row and names the concrete observation. `/complete-feature` step 9 and the AS_BUILT entry are written from the plan, so the delivery record would under-report the two tests, and a verifier following the focused checks and mutation proof would never exercise the VOI transposed test or the index-half guard individually. This is a recurrence of the pass-2 D1 class (the plan's scope/write-ownership count was stale then too).
**Evidence**: `grep -n "fn a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone\|fn keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one"` returns `:6426` and `:6473`, the plan's scope list at `:138-145` and dependencies list at `:273-280` contain neither. The copy's base run has 125 tests, the pre-fix run shows both new tests fail for the stated reasons.
**Scope and regression**: plan only, no code or pixels. Smallest fix: change "eight" to "ten" at `:137` and `:272`, add both names to the Scope and Dependencies lists, add two rows to the Tests table at `:344-354`, add two commands to the focused checks at `:290-297`, cite the VOI transposed test in AC7 at `:226`, add an AC (or extend AC9 at `:228`) for the index half, and name the index-half mutation and the VOI transposed test in the mutation proof at `:321-329`.

## Smells

None.

## Nitpicks

- **N1**: `crates/ocelli-wasm/src/session.rs:863-864` says "With no item installed it changes nothing". A repeated enable 0 with no item installed calls `keep_voi_lut` (`:917`), which for a resident matching entry removes and reinserts it (`:974-978`), moving its recency. My probe: after the enable 0, shrinking the budget to 16 evicts the other entry and leaves the displayed entry (`index0=true index1=false`), so the call changed the eviction order. The plan's `:207-209` acknowledges the recency change. This is the same claim pass-1 N5 and pass-2 N5 flagged in the plan, the plan was fixed, the doc comment was not. Smallest fix: "With no item installed it changes no item state and moves the matching entry's recency."

## Verified clean

- The code fix is complete and correct on every write route. Both remove-then-insert-with-label arms are gated by `is_resident` (content id plus both axes, `image.rs:934-943`, which reads through `Lru::peek` and moves no recency). `cache_frame` and `cache_committed_frame` insert their own content and extent, not a relabel. `show_resident`'s stale removal, `release_frame`, `release_series`, `configure_stack`, `clear_selected_source`, mask disable, VOI LUT disable and restore_snapshot were each traced, none writes a label, mask or table onto an entry chosen by key alone.
- Question 2: no legitimate caller silently loses an attach. `accept_voi_lut` checks `displays_identity` (`:889`), `restore_snapshot` passes a bound triple only when it equals `displayed_identity` (`:1521-1523`), and the enable 0 path also passes the new guard. The cache charge and the drawn pixels are unchanged on those paths.
- The new tests fail on the pre-fix bodies or under the named mutations for the stated reasons: the two relabel tests and the guard-content test fail on `ffe97ca9`, the same-content extent test fails on `ffe97ca9` (105 vs 16), the non-square test passes on `ffe97ca9` and goes red under the axis swap (32 vs 121), the VOI transposed test goes red under the transpose (128 vs 32), the guard index test goes red when the index half is dropped (128 vs 32). The full lib suite is green at 125 passed.
- Normative quotations are verbatim at `docs/hld/06-memory-and-cache.md:20`, `docs/hld/17-cache-and-allocation.md:33` and `:39`, `docs/hld/26-differentiating-capabilities.md:80` (section 31), `docs/lld/cache.md:522-524` and `:548-555`, `docs/lld/public-api.md:126-128`, `docs/lld/viewport.md:326-329`, `docs/hld/22-testing-and-tolerance.md:50`, `docs/hld/24-agent-code-standards.md:47-48` and `:60`, `CLAUDE.md:20-21`, and the allocation notes. The consumer map line citations (`session.rs:374`, `:439`, `:595`, `:632`, `:755`, `:880`, `:955`, `:1030`, `:1070`, `image.rs:934`) are correct. The approach citations (`:825-840`, `:955-983`, `:889`, `:692-703`, `:1521-1539`) are correct.
- The plan has all three tier rows, the fixture-not-applicable reason citing PS3.3 C.9.2 and C.11.2, the parity "none" row, "Deviations: None", and both LLD and user-docs impact sections. `README.md:149`, `examples/folder-viewer/src/use.html:440` and `:444` and `more.html` are consistent with the restored behaviour.
- The out-of-scope section states the adjacent gap accurately: `cache_frame` inserts a fresh `CommittedFrame` at `session.rs:490-491` with no mask or table (`image.rs:435-436`), a repeated identical accept or enable-1 accept returns before the cache arm, and a later show restores nothing and draws unmasked or windowed. It is present at `ffe97ca9` and is not a regression from F-323.
- No `unsafe`, no new `as` cast, no em-dash or prose semicolon in the added comments or the plan. `prose_check` is clean over 2488 files and the untracked plan scans with 0 problems. `fmt`, `clippy -D warnings`, `backlog_check` and `deviation_check` are green.
- The intake rows match F-322's convention, the sprint count is 2 stories, 4 weeks.

## Limitations and handoff

- No GPU, oracle, wasm32 target, browser or the other feature builds (conformance-worker, waveform-worker, render-worker, mpeg2-worker, decode-worker, volume-worker). I ran the default lib suite and the `video-worker` lib suite only.
- The out-of-scope gap has no F-ID in `docs/sprints/allocation.json`. The plan says "Filed separately", that filing is outside this story.
- D1 needs remediation: update the plan's scope, dependencies, tests table, focused checks, AC7/AC9 and mutation proof to name the two new tests and the index-half mutation. N1 needs a one-line doc-comment correction.
- This is a bounded review of the changed material, not completion or sprint readiness.
- I did not write `.claude/reviews/F-323-...` because this task is read-only and forbids tracked edits, the report is here.

# REPORT

**Result**: 1 defect (D1, the plan's test inventory says eight tests while the tree has ten and omits `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` and `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` from the scope, dependencies, tests table, focused checks, AC7/AC9 evidence and mutation proof), 0 smells, 1 nitpick (N1, `session.rs:863-864` says a repeated enable 0 with no item installed "changes nothing", but it moves the matching entry's recency, my probe confirms the eviction order changes). The code fix itself is complete and correct on every write route I traced, the guard's legitimate callers still attach, and all pass-4 findings are resolved in code.

**Files I changed**: none tracked. I created `/tmp/opencode/f323-p5` and `/tmp/opencode/p5-target` for the pre-fix, mutation and probe runs, then deleted both (confirmed absent by `ls`, exit 2). I did not write `.claude/reviews/F-323-...` because the task forbids tracked edits. The worktree is unchanged.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git status --porcelain && git diff --stat && git diff | sha256sum` before and after. Both show the same six modified files, `6 files changed, 570 insertions(+), 33 deletions(-)`, and diff sha256 `7d372fafe49b03b8add86d0820dc9dfeb3f009357ba5b5f900143cb52a8e2d3c`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro5-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 125 passed.
- `... --features video-worker` returned exit 0 with 285 passed.
- `cargo fmt --all -- --check` returned exit 0. `... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0.
- `python3 scripts/prose_check.py` returned exit 0 over 2488 files. `prose_check.scan` on the untracked plan returned 0 problems. `backlog_check` and `deviation_check` returned exit 0.
- The copy's base run returned 125 passed. The pre-fix run returned 116 passed and 9 failed. The axis swap returned 2 failed (non-square 32 vs 121, VOI transposed 128 vs 32). The extent removal returned 3 failed. The guard-content mutation returned 1 failed (112 vs 16). The guard-index mutation returned 1 failed (128 vs 32). The `keep_voi_lut` transpose returned 1 failed (128 vs 32). The recency probe returned `PROBE index0=true index1=false`. The copy and its target directory are deleted.
