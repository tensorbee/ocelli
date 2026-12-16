# F-323 review, pass 2

**Reviewed**: the uncommitted worktree at `ffe97ca9`, branch `story/F-323`. Tracked diff: `crates/ocelli-wasm/src/session.rs` plus the five `docs/sprints/*` intake rows, `6 files changed, 318 insertions(+), 25 deletions(-)`, diff sha256 `7d1c23bd7df39c655b77983e0653b9b860378f93d35d6d7508710b02007a48ca`, `session.rs` sha256 `da34cef5...`, untracked plan `.claude/plans/F-323-design.md` sha256 `5e5fd316...`. The worktree was not modified by this pass, and the same diff hash, stat and file hashes were observed before and after. The pre-fix, mutation and probe runs happened in a throwaway copy at `/tmp/opencode/f323-p2` with `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro2-p2`, both since deleted. I did not run `git stash`, `git checkout` or any destructive git command.
**Author / reviewer**: the author is the agent that produced the uncommitted change. This is an independent reviewer. Author identity cannot be established from the tree. This pass authored none of the reviewed material.
**Result**: 1 defect, 1 smell, 4 nitpicks. Pass-1 D1, S1, S2 and N1 to N5 are closed and re-proven. The new findings are remediation artefacts: two stale test counts in the plan, and a precondition that cannot fire.
**Pass line**: F-323, pass 2, 1 defect, 1 smell, 4 nitpicks.

## Acceptance challenged

- **AC1, AC2, AC5**: a prefetch C1 under the displayed key is not relabelled, the show for C0 is a stale removal returning 0, and the drawn bytes stay. Rejects the key-only relabel and a fix that drops the displayed frame's presentation state.
- **AC3**: enable 0 after a prefetch. Rejects a disable that removes the occupant and relabels it.
- **AC7**: two independently derived discriminating cases, neither shipped before pass 2. A non-square 2 by 4 resident frame must still charge its mask, which rejects the transposed predicate. A same-content C0 at 4 by 1 under a 2 by 2 display has the **same pixel count**, so it rejects both a content-only and a pixel-count predicate. I derived the expected charge from `CommittedFrame::bytes` (`crates/ocelli-cache/src/image.rs:513-529`) by hand, 8 samples x 4 bytes = 32, then 32 + 1 + `size_of::<PresentationMask>()` + 2 x `size_of::<usize>()`.
- **Composition, restore**: `restore_snapshot` (`session.rs:1533`) is an unchanged consumer of the changed `keep_voi_lut`. I derived its expected behaviour: `kept = Some(bound)` only when the snapshot's full triple equals the displayed triple (`crates/ocelli-viewport/src/commands.rs:612-629`), so the adopted-payload match passes and the table still attaches. With a prefetch replacement under the key the entry must be left alone. My probe confirms this and confirms the old body relabelled it.
- **Composition, enable 0**: my probe confirms the repeated disable pushes no cache event (16-byte ring header only), keeps `used`, keeps identity, and moves recency, which is what plan:190-194 claims.
- **Composition, epoch change**: `configure_stack` clears `adopted_payload` (`session.rs:415` to `:513`), so every accept answers `Stale` and `keep_voi_lut` is never reached with a stale triple.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro2-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 120 passed |
| `cargo fmt --check` | worktree | now | exit 0 |
| `CARGO_TARGET_DIR=.../target-micro2-f323 cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0, `Finished` |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, 2488 files clean |
| `python3 scripts/backlog_check.py`, `python3 scripts/deviation_check.py` | worktree | now | exit 0 each, 346 F-IDs, 39 deviations |
| copy, 5 named tests on current code | /tmp copy | now | 5 passed |
| copy, pre-fix `session.rs:817-824` and `:932-941` bodies restored, same 5 tests | /tmp copy | now | 4 failed, 1 passed. Mask, VOI accept and disable each panic with "the replacement was relabelled as the displayed frame". The extent test panics with "a 2 by 2 mask is not charged to a 4 by 1 entry", left 105 right 16. The non-square test stays green, which the plan does not claim |
| copy, `columns: displayed.rows, rows: displayed.columns` in both predicates, full lib suite | /tmp copy | now | 1 failed, 119 passed. Only `a_non_square_frame_is_charged_its_mask_beside_its_samples`, left 32 right 121 |
| copy, extent removed from `ImageCache::is_resident`, full lib suite | /tmp copy | now | 2 failed, 118 passed. `a_mask_accept_leaves_same_content_other_extent_alone` (left 105 right 16) and the existing `residency_is_not_a_use` |
| copy, probe: snapshot over A's table, prefetch C1 under A's key, restore | /tmp copy, current code | now | passed, C1 keeps its identity, A's table still installed and drawn |
| same probe, old `keep_voi_lut` body | /tmp copy | now | failed, "the restore relabelled the prefetched replacement" |
| copy, probe: enable 0 twice, ring and `used` | /tmp copy, current code | now | passed, ring 16 bytes (header only), `used` unchanged, C0 still resident |
| copy, `keep_voi_lut`'s adopted-payload `else { return; }` replaced by `panic!`, full lib suite | /tmp copy | now | 120 passed, no panic, so the branch never fires |

## Defects

### D1, the plan's scope and write-ownership still say two tests, the change adds five

**Where**: `.claude/plans/F-323-design.md:132-133` and `:247-248`.
**What**: "In scope: the mask accept arm in `accept_presentation_mask`, the `keep_voi_lut` body, and the two session tests that pin them." and "The two tests live in that file's test module." The reviewed diff adds five tests, `git diff crates/ocelli-wasm/src/session.rs | grep -cE '^\+.*#\[test\]'` returns 5: the two relabel tests, `a_voi_lut_disable_leaves_a_prefetched_replacement_alone`, `a_non_square_frame_is_charged_its_mask_beside_its_samples` and `a_mask_accept_leaves_same_content_other_extent_alone`, plus the `cache_at` helper. The plan's own Tests table at `:300-304` lists five new unit rows, so the plan contradicts itself.
**Why it is wrong**: `/microscope` severity table, a claim in prose that is false is a defect. `/design` requires the scope and write-ownership sections to name the change, and `/complete-feature` step 9 reads the plan as the record of what changed. A reader would believe three tests are outside the reviewed scope.
**Evidence**: the two plan lines read above, the `grep -cE` count of 5, and the Tests table. The remediation added the three tests and updated the acceptance rows, focused checks and Tests table, but not these two sentences.
**Scope and regression**: plan only, no code or pixels. Smallest fix: say "the five session tests that pin them" and "The five tests live in that file's test module", or list the five names.

## Smells

### S1, the adopted-payload precondition in `keep_voi_lut` cannot fire

**Where**: `crates/ocelli-wasm/src/session.rs:951-956`, plan `:224-227`.
**What**: the new body returns early unless `adopted_payload.index == index && adopted_payload.content == content`. All three callers already guarantee it. `accept_voi_lut` checks `displays_identity` first (`:884`, `:775`), which compares the same index and content (`:692-703`). `restore_snapshot` passes `bound.index` and `bound.content` only when `restore_bound` returned `kept = Some`, which the closure produces only for a full-triple match with `displayed` (`:1512-1521`, `crates/ocelli-viewport/src/commands.rs:612-629`).
**Failure mechanism**: the plan presents the match as part of the predicate, so a reader believes the attach is conditional on it. It never is. I replaced the branch with `panic!("PROBE the adopted payload filter fired")` and ran the whole lib suite, 120 passed with no panic. A future caller that passes a mismatched triple is silently skipped rather than refused, which is a different policy from the `Stale` refusal `displays_identity` gives, and no test distinguishes the guard from its absence.
**Why it is wrong**: `/microscope` section 4, things that exist and nothing executes. Precedent `.claude/reviews/F-029-working-pass-1.md:52-70`, which classifies an unreachable guard as a smell rather than a defect because the refusal is correct when it fires.
**Evidence**: the panic probe above. The same applies to the `else { return; }` after `is_resident` at `:968-970`, which cannot fire because `is_resident` peeks the same entry that `remove` then takes.
**Scope and regression**: no behaviour change today. Smallest fix: keep the precondition and add a test that calls `keep_voi_lut` directly with a mismatched triple and asserts the key is untouched, which the child test module can do, or drop the branch and say in the doc comment that the callers pre-check the identity.

## Nitpicks

- **N1**: `.claude/plans/F-323-design.md:42` labels the quote "HLD section 26". `docs/hld/26-differentiating-capabilities.md:80` is in section 31, `## 31. The compute subsystem` at `:59`. HLD section 26 is Performance rules, `docs/hld/23-performance-rules.md:18`. The file and line are correct and the quote is verbatim. Other plans cite the same file as section 31, for example `.claude/plans/F-004-design.md:81`.
- **N2**: `.claude/plans/F-323-design.md:272` is `cargo test -p ocelli-wasm -j 3 --features <each worker feature>`, a placeholder where `/design` asks for exact commands. The remediation ran only `--features render-worker`.
- **N3**: `crates/ocelli-wasm/src/session.rs:852-854` still says the item "is also kept on that frame's cache entry" without the replacement qualifier the mask's public doc now states at `:736-745`. It is not false, because the entry it names does not exist in the replaced case, but the asymmetry means the VOI accept's public doc does not state the rule this story exists to enforce.
- **N4**: two compositions share the guarded arms and are correct by inspection, but have no test: restore with a prefetch replacement (my probe above shows it relabelled at `ffe97ca9`) and mask disable with a replacement. The guard itself is tested by the accept and disable tests, so this is coverage, not correctness.

## Verified clean

- Pass-1 findings re-proven closed. D1, `public-api.md` now says no new prose is needed and `viewport.md:326-329` is cited, and "promotion draft" is gone. S1, the two extent tests go red under the axis swap and under the extent removal. S2, the disable test goes red on the pre-fix body. N1, quote ranges are now `522-524`, `548-555`, `126-128`, `326-329` and each quote is verbatim at those lines. N2, `use.html:440` and `:444` are the right lines. N3, both comments and AC5 say stale entry and F-224 removal. N4, AC4 says post-accept bytes. N5, plan `:190-194` separates enable 0, and my probe confirms it.
- Every write of a label, mask or table to a cached entry was traced. `insert` with a content id happens only at `cache_frame:491`, `cache_committed_frame:666`, the mask arm `:835` and `keep_voi_lut:972`. The first two insert their own content and extent. The other two are guarded by `is_resident`. `set_mask` on a cached frame is only `:834`, `set_voi_lut` only `:971`. No other crate touches `ImageCache<CommittedFrame>`, and `show_resident:1133` and `release_frame:1184` only remove. `configure_stack:415` clears the adopted payload. No route writes presentation state onto an entry chosen by key alone.
- Question 2, no legitimate caller silently loses the attach. `restore_snapshot` passes the bound triple only when it equals the displayed triple, and the existing `a_snapshot_table_is_bound_to_the_frame_it_was_captured_on` proves the re-attach by restoring the table from the entry after `enable 0`. Enable 0 pre-checks `displays_identity`. No charge or drawn pixel changes on either path.
- The two relabel tests and the disable test fail on the pre-fix bodies for the stated reason, the identity assertion, and the extent test fails on the charge. The non-square test is the only test that catches the axis swap in the whole lib suite.
- No new `as` cast, no `unsafe`, no em-dash or prose semicolon in the added comments or the plan. The plan has the tier rows, the fixture-not-applicable reason with PS3.3 C.9.2 and C.11.2, parity "none", "Deviations: None", and both LLD and user-docs sections. The intake rows match F-317 and F-318's "predates" convention, the sprint count is 2 stories and 4 weeks, and M23 and the dependencies match F-322.
- `README.md:149`, `use.html:440` and `:444`, and `more.html` are consistent with the restored behaviour and none is left stale.

## Limitations and handoff

- No GPU, oracle, wasm32, browser or feature builds beyond the default lib run. `accept_presentation_mask` and `accept_voi_lut` are `#[cfg(not(feature = "video-worker"))]`, so the video build's only caller of `keep_voi_lut` is `restore_snapshot`. The other worker features were not built.
- The restore-with-replacement and mask-disable-with-replacement compositions have no shipped test.
- The worktree's `docs/sprints/*` edits were reviewed as intake rows only. No ledger or gate command was run, per the task rules.
- This is a bounded review of the changed material. D1 and S1 need remediation, then a fresh independent pass on the changed material. It is not completion or sprint readiness.

# REPORT

**Result**: 1 defect, 1 smell, 4 nitpicks. Pass-1 D1, S1, S2 and N1 to N5 are closed and re-proven by my own mutations. The code fix is complete on every route I traced, and the five new tests are discriminating. The pass is not clean for two reasons. The plan's scope and write-ownership sections still say two session tests where the diff adds five. And the new adopted-payload precondition in `keep_voi_lut` cannot fire, which the plan presents as part of the predicate.

**Files I changed**: none tracked. I wrote no `.claude/reviews/F-323-...` because this task is read-only and forbids tracked edits, so the report is here. Probe tests were written only in the throwaway copy `/tmp/opencode/f323-p2`, never in the worktree, and that copy and `/data/projects/ocelli-wt/target-micro2-p2` are deleted.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git diff --stat && git diff | sha256sum` before and after the pass. Both show `6 files changed, 318 insertions(+), 25 deletions(-)` and diff sha256 `7d1c23bd7df39c655b77983e0653b9b860378f93d35d6d7508710b02007a48ca`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro2-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 120 passed.
- `cargo fmt --check` returned exit 0. `cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0. `python3 scripts/prose_check.py` returned exit 0 over 2488 files.
- The copy's pre-fix, axis-swap, extent-removal and panic-probe runs are summarised in the Evidence table above. The copy and its target dir are removed.
