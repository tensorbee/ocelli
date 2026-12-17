# F-323 review, pass 1

**Reviewed**: the uncommitted worktree diff at `ffe97ca9` (`crates/ocelli-wasm/src/session.rs` plus the `docs/sprints/*` intake rows) and the untracked `.claude/plans/F-323-design.md`. The worktree was not modified by this pass. `git diff --stat` is identical before and after (6 files, 213 insertions, 25 deletions). I did not run `git stash` because rule 2 forbids it. The old-code and mutation experiments ran in a throwaway copy under `/tmp/opencode/f323-old`, which I deleted.
**Author / reviewer**: the author is the agent that produced the uncommitted change. This pass is an independent reviewer. The author's identity cannot be established from the tree.
**Result**: 1 defect, 2 smells, 5 nitpicks.

## Acceptance challenged

- AC1 and AC2: a prefetch C1 at the displayed 2x2 extent is not relabelled, the displayed frame draws its own bytes. Rejects the key-only relabel.
- AC5: the resident show for C0 is a stale mismatch, not a hit. It returns `Ok(0)` and leaves the display as it was.
- AC7: the predicate is by content id and both axes. I derived two discriminating cases the shipped tests do not contain: a non-square 2x4 resident frame must still charge its mask (a swapped-axis predicate would not), and a same-content C0 at 4x1 must not take a 2x2 mask (a content-only predicate would).
- Composition: `cache_frame` (`session.rs:439`), `commit_cached_frame` (`:632`), `restore_snapshot` (`:1501`), `configure_stack` (`:374`), mask disable (`:767-840`), VOI LUT disable (`:890-896`). Every route that writes a mask or table goes through the two guarded arms. No route writes a label, mask or table onto an entry chosen by key alone. The restore call at `:1533` only runs when `restore_bound` returns `kept = Some`, which happens only when the snapshot's bound triple equals the displayed triple (`crates/ocelli-viewport/src/commands.rs:617-633`). It is not a mismatched caller.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 117 passed |
| `cargo fmt --all -- --check` | worktree | now | exit 0 |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f323 cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, "OK: voice rules clean over 2488 file(s)" |
| `python3 scripts/backlog_check.py` | worktree | now | exit 0, "OK: 346 F-IDs, 262 done, 5 hooks scheduled in Phase 1, 2 import defects declared" |
| `python3 scripts/deviation_check.py` | worktree | now | exit 0, "OK: 39 deviations declared, every citation resolves" |
| pre-fix bodies from `git show ffe97ca9:...` restored in the /tmp copy, `cargo test -p ocelli-wasm -j 3 --lib a_mask_accept_leaves_a_prefetched_replacement_alone` | /tmp copy, new tests, old mask arm | now | exit 101, "the replacement was relabelled as the displayed frame" |
| same for `a_voi_lut_accept_leaves_a_prefetched_replacement_alone` | /tmp copy, new tests, old `keep_voi_lut` | now | exit 101, "the replacement was relabelled as the displayed frame" |
| swap mutation `columns: displayed.rows, rows: displayed.columns` in both arms, `cargo test -p ocelli-wasm -j 3 --lib` | /tmp copy, current tests | now | exit 0, 117 passed |
| probe A, non-square 2x4 resident frame charges its mask | /tmp copy, current code | now | passed |
| probe A under the swap mutation | /tmp copy | now | failed, "a non-square resident frame still charges its mask" |
| probe B, commit C0 2x2 then `cache_at` C0 4x1, accept a 2x2 mask, assert charge stays 16 | /tmp copy, current code | now | passed |
| probe B under the pre-fix bodies | /tmp copy | now | failed, "a 2 by 2 mask is not charged to a 4 by 1 entry" |
| probe, repeated `enable 0` after a table install | /tmp copy, current code | now | no cache event (ring stayed 16 bytes), same `used` |

## Defects

### D1, the LLD impact misdescribes `docs/lld/public-api.md:126` and points at an undefined draft

**Where**: `.claude/plans/F-323-design.md:310-314`, `docs/lld/public-api.md:126-128`.
**What**: the plan says `docs/lld/viewport.md:326-331` and `docs/lld/public-api.md:126` "describe the accept as keeping the mask or table on 'that frame's cache entry'". `public-api.md:126-128` says only that the render module's `accept_presentation_mask` accepts the wire beside the frame commit, so the library surface sees the toggle, the two reply headers and the notice text. It never mentions a cache entry. `grep -n "cache entry" docs/lld/public-api.md` finds nothing. The same sentence says `/complete-feature` step 9 uses "the wording in the promotion draft", and `grep -rn "promotion draft" .claude/ docs/` finds only this plan, so that draft is not in the tree.
**Why it is wrong**: `.claude/commands/complete-feature.md` step 9 says "Read the plan's `## LLD impact` list and update exactly those files" and "If `## LLD impact` is missing or wrong, that is a defect the review should have caught. Fix the plan too." The microscope severity table counts a false prose claim as a defect.
**Evidence**: the file reads above and the two greps.
**Scope and regression**: plan only, no code or pixels. Step 9 would edit `public-api.md` on the strength of a sentence that is not there, and cannot find the referenced draft. Smallest fix: cite `viewport.md:326-329` for the table, say whether `public-api.md` needs new prose for the mask's cache charge, and name or drop the promotion draft.

## Smells

### S1, the extent half of the new predicate is unexercised

**Where**: `crates/ocelli-wasm/src/session.rs:826-830` and `:960-964`, the new tests at `:5269` and `:6172`, plan AC7 at `.claude/plans/F-323-design.md:207`.
**What**: both new tests use a 2x2 displayed frame and a 2x2 replacement, so they exercise the content id only. The only `cache_at` calls are at `:5278` and `:6180`, both C1 at 2x2. No test prefetches the same content id at different columns or rows under the displayed key. `a_mask_extent_that_only_swaps_the_axes_refuses` (`:5585`) exercises the mask wire's extent against the committed extent, not the cache source's extent in the new predicate.
**Failure scenario**: a transposed predicate (`columns: displayed.rows, rows: displayed.columns`) ships and nothing goes red. I swapped both arms in the /tmp copy and the full lib suite stayed green (117 passed, exit 0). A content-only predicate attaches a 2x2 mask to a 4x1 entry. `CommittedFrame::set_mask` does not validate the extent (`crates/ocelli-cache/src/image.rs:457-467`) and `CpuRaster::set_mask` does not either (`crates/ocelli-render/src/cpu.rs:279-282`), so a later show would draw the mask at the wrong pixels.
**Why it is wrong**: microscope section 2, "A test that passes both ways is a defect". Plan AC7 claims the predicate is by both axes, but the named observations do not establish the axis half.
**Evidence**: the swap mutation (117 green), probe A (green on the fix, red on the swap), probe B (green on the fix, red on the pre-fix bodies).
**Scope and regression**: no shipped test catches the axis swap or the same-content/other-extent case. Smallest regression: two tests. (A) a 2x4 resident frame whose mask accept still charges `32 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>()`. (B) commit C0 at 2x2, `cache_at` C0 at 4x1, accept a 2x2 mask, assert `used` stays 16 and `frame_resident(0, epoch, C0, 4, 1)` stays true. Both pass on the current tree, A goes red under the axis swap, B goes red under the pre-fix code.

### S2, AC3's named evidence does not exercise enable 0 with a replacement

**Where**: plan AC3 at `.claude/plans/F-323-design.md:203`, `crates/ocelli-wasm/src/session.rs:890-896` and `:950-976`.
**What**: AC3 claims "A VOI LUT accept enable 0 ... leaves a replacement alone" and names the existing `a_voi_lut_belongs_to_its_frame_across_commits_and_resident_shows` plus the AC2 test's identity assertions. The AC2 test is enable 1. The existing enable-0 tests have the displayed entry resident, so none exercises enable 0 after a prefetch replaced the displayed key. The shared `keep_voi_lut` guard is the same, so the code is likely correct, but the plan's evidence claim is not established.
**Failure scenario**: a disable implementation that removes whatever sits under the key and reinserts it labelled with the displayed content would pass every shipped test. The replacement would lose its identity and the displayed frame would lose the table's cache charge.
**Why it is wrong**: microscope section 2 and the composition rule, "Tests for one entry point do not prove another, even when both share a constructor."
**Evidence**: the only `cache_at` call sites are the two new tests. `grep -n "cache_at("` shows `:5278` and `:6180`. No enable-0 test follows a prefetch.
**Scope and regression**: no shipped test. Smallest regression: after `cache_at` C1 at 2x2, `accept_voi_lut(0, 0, false, 0, epoch, C0)` must return `Ok(1)`, drop stage 2, leave `frame_resident(0, epoch, C1, 2, 2)` true and `frame_resident(0, epoch, C0, 2, 2)` false.

## Nitpicks

- **N1**: four normative quote ranges over-extend by one to three lines, though the quoted text is verbatim. `docs/lld/cache.md:522-525` (quote is 522-524), `docs/lld/cache.md:548-556` (quote is 548-555), `docs/lld/public-api.md:126-129` (quote is 126-128), `docs/lld/viewport.md:326-331` (quote is 326-329).
- **N2**: plan line 320 cites `examples/folder-viewer/src/use.html:442-443` for "a `showResident` miss or stale entry returns false and removes the entry". Line 442 is `if (showResident(session, slot)) {`. The sentence is at line 440 and line 444. The claim is true of the file, the line range is wrong.
- **N3**: "misses the replacement" in plan AC5 (line 205) and the new test comments (`:5300-5302`, `:6195-6197`) is inaccurate. The show is a stale mismatch that removes the entry (F-224), as the plan's own state table at line 171 says. The asserted `Ok(0)` and unchanged display are correct.
- **N4**: plan AC4 (line 204) says "the drawn bytes are unchanged by the accept". The mask accept changes the masked pixel to 255, and the VOI LUT accept changes the drawn bytes from the window to the table. The tests assert the post-accept bytes, which is the right observation.
- **N5**: plan lines 189-190 say "A repeated identical accept returns before the cache arm". That holds for the mask and enable 1, not for enable 0. Enable 0 calls `keep_voi_lut` (`:895`), which removes and reinserts the resident entry (`:968-972`). The probe showed no cache event and the same `used`, so the charge claim holds, but the mechanism sentence and the "no-op" wording do not, and the entry's recency moves.

## Verified clean

- The mask arm (`:825-840`) and `keep_voi_lut` (`:950-976`) both build `CommittedSource` from the adopted payload's content and extent and call `ImageCache::is_resident` before the remove and insert. `is_resident` compares content and both axes exactly (`crates/ocelli-cache/src/image.rs:934-943`) and reads through `Lru::peek`, moving no recency.
- Every other `frames.remove` and `insert` route was checked. `cache_frame` (`:491`) and `cache_committed_frame` (`:666`) insert their own content and extent, not a relabel. `show_resident`'s stale removal (`:1133`) is F-224. `release_frame` and `release_series` are the caller's act. `configure_stack` (`:415`) and `clear_selected_source` (`:513`) clear the adopted payload, so the keep guard returns. `restore_snapshot`'s keep call (`:1533`) only runs for `kept = Some`, which `restore_bound` produces only when the snapshot's bound triple equals the displayed triple (`crates/ocelli-viewport/src/commands.rs:617-633`). Mask disable uses the mask arm. VOI LUT disable uses `keep_voi_lut`. No route writes a label, mask or table onto an entry chosen by key alone.
- The two new tests fail on the pre-fix bodies for the stated relabel reason. Both exit 101 at "the replacement was relabelled as the displayed frame" (mask assertion at `:5288-5291`, VOI at `:6185-6188`). The failing assertion is the identity check, not the drawn-pixel check, so the "draws the replacement's pixels" sentence is the cause but not the observed failure.
- The full lib suite, fmt, clippy, prose check, backlog check and deviation check all pass on the current tree. No `unsafe`, no new `as` cast, no em-dash or prose semicolon in the added comments or the plan. The plan has all three tier rows, the fixture-not-applicable reason, the parity "none" row, "Deviations: None", and LLD and user-docs impact sections.

## Limitations and handoff

- No GPU, oracle, wasm32 target or feature-build runs. The `video-worker` build compiles the mask restore out. I did not run the feature builds the plan lists.
- The restore-with-replacement and disable-with-replacement combinations have no test. The restore shares the `keep_voi_lut` guard and its attach path is covered by `a_snapshot_table_is_bound_to_the_frame_it_was_captured_on`.
- This pass is a bounded clean review of the changed material, not completion or sprint readiness. D1 and S1 need remediation, then a fresh independent pass on the changed material.

# REPORT

**Result**: 1 defect (D1), 2 smells (S1, S2), 5 nitpicks. The code fix is complete and correct on every route I traced, and the two new tests do fail on the pre-fix bodies for the relabel reason. The pass is not clean because the plan's LLD impact is false about `public-api.md` and points at a draft that is not in the tree, and because the extent half of the new predicate and the disable-with-replacement case have no discriminating test.

**Files I changed**: none tracked. I copied the worktree to `/tmp/opencode/f323-old` for the old-code, mutation and probe experiments, then deleted that copy and `/data/projects/ocelli-wt/target-micro-f323-old`. I did not write `.claude/reviews/F-323-...` because the task is read-only and forbids tracked edits. The worktree is unchanged.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git status --short && git diff --stat` before and after the pass. Both show the same 6 modified files and `6 files changed, 213 insertions(+), 25 deletions(-)`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 117 passed.
- `cargo fmt --all -- --check` returned exit 0.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f323 cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0.
- `python3 scripts/prose_check.py` returned exit 0 over 2488 files.
- The pre-fix, swap-mutation and probe runs are in `/tmp/opencode/old-mask.log`, `old-voi.log`, `swap.log`, `probe-fixed.log`, `probe-swap.log`, `probe-old.log` and `probe-enable0.log`.
