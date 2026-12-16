# F-323 review, pass 3

**Reviewed**: the uncommitted worktree diff at `ffe97ca9` (`crates/ocelli-wasm/src/session.rs`, 481 changed lines, the six-file diff is 475 insertions, 33 deletions) plus the untracked `.claude/plans/F-323-design.md`. The worktree was not modified. `git diff | sha256sum` is `3b579d642afcae5623ea5d78cd4364a5be9e3ed88395633e949ebac90453838a` before and after this pass, and `git diff --stat` is identical (`6 files changed, 475 insertions(+), 33 deletions(-)`).
**Author / reviewer**: the author is the agent that produced the uncommitted change. This pass is an independent reviewer. The author's identity cannot be established from the tree.
**Result**: 1 defect, 0 smells, 3 nitpicks.

## Acceptance challenged

- AC1/AC2 (relabel): a prefetch C1 at the displayed 2x2 extent is not relabelled, the displayed frame draws its own bytes. Rejects the key-only relabel.
- AC3 (enable 0): a replacement is not removed or relabelled, stage 2 drops the table, the displayed content stays absent.
- AC5 (stale show): the resident show for C0 finds C1 as a stale entry, removes it (F-224), returns `Ok(0)`, and leaves the display as it was.
- AC7 (axes and extent): a 2x4 resident frame still charges its mask (a swapped-axis predicate misses it), and a same-content C0 at 4x1 does not take a 2x2 mask (a content-only predicate accepts it).
- AC9 (guard): a direct `keep_voi_lut` with a content that is not the displayed one refuses before the cache arm.
- AC10 (compositions): snapshot restore and wire-form mask disable over a prefetch replacement.
- Composition challenges: `configure_stack` with the same keys, a same-content prefetch, and the restore/disable routes.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro3-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 123 passed |
| `cargo fmt --all -- --check` | worktree | now | exit 0 |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro3-f323 cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, "OK: voice rules clean over 2488 file(s)" |
| `python3 -c "...prose_check.scan('.claude/plans/F-323-design.md')..."` | untracked plan (blind to `git ls-files`) | now | 0 problems |
| copy, pre-fix `session.rs:817-824` and `:948-956` bodies restored, full lib suite | `/tmp/opencode/p3`, throwaway | now | 116 passed, 7 failed. Mask, VOI accept, VOI disable, snapshot restore and mask disable panic "the replacement was relabelled as the displayed frame". The extent test panics "a 2 by 2 mask is not charged to a 4 by 1 entry", left 105 right 16. The keep_voi_lut test panics "the refused table was charged". The non-square test stays green, which the plan does not claim |
| copy, `columns: displayed.rows, rows: displayed.columns` in both predicates, full lib suite | throwaway | now | 122 passed, 1 failed: `a_non_square_frame_is_charged_its_mask_beside_its_samples`, "a non-square resident frame still charges its mask" |
| copy, extent removed from `ImageCache::is_resident`, full lib suite | throwaway | now | 121 passed, 2 failed: `a_mask_accept_leaves_same_content_other_extent_alone` (left 105 right 16) and `residency_is_not_a_use` |
| copy, `keep_voi_lut` filter changed to ignore the content half, guard test | throwaway | now | exit 101, "the refused table was charged" |
| copy, probe: `configure_stack` same keys, new epoch, `frame_resident` and `show_resident` | throwaway, current code | now | query true, show `Ok(1)`, not 0 |
| copy, probe: same-content prefetch, repeated identical accept, resident show | throwaway, current code and pre-fix bodies | now | both fail, the accepted mask/table is dropped by the show. Pre-existing on `ffe97ca9` |

## Defects

### D1, the plan's `configure_stack` state row says every query and show answers 0 at the new epoch

**Where**: `.claude/plans/F-323-design.md:185` (`| Any cached state | \`configure_stack\` | New epoch, every query and show answers 0 | The cache is kept |`), contradicted by `.claude/plans/F-323-design.md:165` ("A stale epoch answers 0 to every query and show").
**What**: the row claims that after `configure_stack` the new epoch makes every query and show answer 0. With the same keys, the cache is kept, the key is unchanged, and a query or show at the new epoch answers for the kept entry.
**Why it is wrong**: `/microscope` severity table, a claim in prose that is false. The existing test `a_stack_change_keeps_the_cache_and_the_epoch_gates_it` (`crates/ocelli-wasm/src/session.rs:4572`) asserts the opposite: after `install_stack` with the same keys, `frame_resident(0, next, C0, 1, 1)` is true and `show_resident(0, next, C0, 1, 1)` is `Ok(1)`, with residency under the old epoch 0.
**Evidence**: my probe in the throwaway copy (`configure_stack` with `[key(5, 0)]`, commit C0 at 2x2, then `frame_resident(0, new_epoch, C0, 2, 2)` and `show_resident(0, new_epoch, C0, 2, 2)`) returned true and `Ok(1)`, the query probe panicked "PROBE a new epoch query answered for an entry committed under the old epoch", and the show probe panicked `left: Ok(1), right: Ok(0)`. The existing test at `:4585-4587` pins the same result.
**Scope and regression**: plan only, no code or pixels. The code's behaviour is intentional and already tested, the row is the false claim. Smallest fix: change `:185` to "A stale epoch answers 0 to every query and show, and a query or show at the new epoch finds a kept entry under an unchanged key", or delete the "every query and show answers 0" clause. This is a bounded plan correction, then a fresh pass.

## Smells

None.

## Nitpicks

- **N1**: the consumer map cites stale line numbers for two unchanged consumers. `.claude/plans/F-323-design.md:160` says `show_resident` (`session.rs:1064`) and `:161` says `frame_resident` (`session.rs:1024`), the functions are at `crates/ocelli-wasm/src/session.rs:1070` and `:1030`. Both citations land in the right function's doc comment, so a reader still finds the function.
- **N2**: `.claude/plans/F-323-design.md:324` says the guard mutation goes red "on the charge and the entry's table". The mutation run fails at `crates/ocelli-wasm/src/session.rs:6370` with "the refused table was charged", the entry's table assertion is after it and is not observed. The test does distinguish the guard, but the plan claims one observation too many.
- **N3**: `.claude/plans/F-323-design.md:225` (AC10) and `:348-349` (Tests) and the test doc comments at `crates/ocelli-wasm/src/session.rs:5388` and `:6674` say the replacement keeps its own "pixels". `a_snapshot_restore_leaves_a_prefetched_replacement_alone` (`:6677`) and `a_mask_disable_leaves_a_prefetched_replacement_alone` (`:5394`) assert `frame_resident` (content id and extent) and `used`, not the entry's samples. The keep_voi_lut test at `:6377` does read `entry.samples()`. Smallest fix: read the entry's samples in the two tests, or drop "pixels".

## Verified clean

- Pass-1 findings re-proven closed. D1: `docs/lld/public-api.md:126-128` is now described correctly and the "promotion draft" reference is gone. S1: the non-square test goes red under the axis swap, and the extent test goes red under extent removal. S2: the enable-0 replacement test goes red on the pre-fix body. N1: quote ranges `522-524`, `548-555`, `126-128`, `326-329` are verbatim. N2: `use.html:440` and `:444` are the right lines. N3: the comments say stale entry and F-224 removal. N4: AC4 says post-accept bytes. N5: enable 0 is separated from the mask and enable-1 no-op.
- Pass-2 findings re-proven closed. D1: the plan now names all eight tests. S1: the guard test goes red when the content half is ignored. N1: `docs/hld/26-differentiating-capabilities.md:80` is cited as section 31. N2: the worker-feature placeholders are exact commands. N3: the `accept_voi_lut` doc carries the replacement qualifier. N4: the snapshot-restore and mask-disable replacement tests exist and go red on the pre-fix bodies.
- The two relabel tests, the VOI disable test, the extent test, the snapshot restore test, the mask disable test and the keep_voi_lut guard test fail on `ffe97ca9`'s bodies for their stated reasons. The non-square test passes there (as expected) and fails under the axis swap.
- Every write of a label, mask or table to a cached entry was traced. The only `remove` then `insert(key, ContentId(..), ..)` pairs are the mask arm (`:831-835`) and `keep_voi_lut` (`:970-978`), both guarded by `is_resident`. `cache_frame` (`:491`) and `cache_committed_frame` (`:666`) insert their own content and extent. `show_resident`'s stale removal (`:1133`) is F-224. `release_frame` and `release_series` only remove. `configure_stack` (`:415`) clears the adopted payload. No other crate calls `set_mask` or `set_voi_lut` on a cached frame, and no route writes presentation state onto an entry chosen by key alone.
- Question 2, no legitimate caller loses an attach. `restore_snapshot` passes a bound triple only when it equals `displayed_identity` (`session.rs:1519-1526`), and enable 0 pre-checks `displays_identity` (`:889`), both satisfy the guard. The guard's mismatch is reachable only by a direct call, which `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` covers. No charge or drawn pixel changes on the legitimate restore and enable-0 paths.
- No `unsafe`, no new `as` cast, no em-dash or prose semicolon in the added comments or the plan.
- The plan has the tier rows, the fixture-not-applicable reason citing PS3.3 C.9.2 and C.11.2, parity "none", "Deviations: None", and both LLD and user-docs impact sections.
- The normative quotations were checked line by line: `docs/hld/06-memory-and-cache.md:20`, `docs/hld/17-cache-and-allocation.md:33` and `:39`, `docs/hld/26-differentiating-capabilities.md:80` (section 31), `docs/lld/cache.md:522-524` and `:548-555`, `docs/lld/public-api.md:126-128`, `docs/lld/viewport.md:326-329`, `docs/hld/22-testing-and-tolerance.md:50`, `docs/hld/24-agent-code-standards.md:47-48` and `:60`, `CLAUDE.md:20-21`, and the `allocation.json` notes are all verbatim at the cited ranges.
- The intake rows match F-322's convention (F-301 in `BACKLOG.md`, E17.8 plus F-301 in `allocation.json`), the sprint count is 2 stories and 4 engineer-weeks, and `README.md:149`, `use.html:440`/`:444` and `more.html` are consistent with the restored behaviour.

## Limitations and handoff

- No GPU, oracle, wasm32 target, browser or feature builds. This pass ran only the default lib suite, `cargo fmt --all -- --check` and `cargo clippy -p ocelli-wasm --all-targets`. The feature builds the plan lists were not run.
- Pre-existing adjacent gap, outside this diff: a same-content, same-extent prefetch replaces the resident entry with a fresh `CommittedFrame` that carries no mask or table. A repeated identical accept then returns before the cache arm (the documented no-op), so the entry stays without the presentation state, and a later `show_resident` of the displayed frame drops the mask/table and draws windowed or unmasked. My probe reproduces it for both the mask and the VOI LUT, and the pre-fix bodies fail identically, so this is present on `ffe97ca9` and is not a regression from F-323. The plan's Scope says a repeated identical accept changes nothing, so it is out of this story's stated scope. Recommend a new story: either a no-op accept must reattach when the resident entry lost its presentation state, or `cache_frame` must preserve the entry's mask/table when the content id and extent match.
- D1 is a one-line plan correction. After it, a fresh independent pass is needed on the changed plan. This is a bounded review of the changed material, not completion or sprint readiness.

# REPORT

**Result**: 1 defect (D1, plan prose: the `configure_stack` state row claims every query and show answers 0 at the new epoch, contradicted by `session.rs:4572` and my probe), 0 smells, 3 nitpicks. All pass-1 and pass-2 findings are resolved and re-proven by my own mutations. The code fix is complete on every write route I traced, and the eight new tests are discriminating. The pass is not clean because the plan's state table contains a false claim.

**Files I changed**: none tracked. I did not write `.claude/reviews/F-323-...` because this task is read-only and forbids tracked edits. I created a throwaway copy at `/tmp/opencode/p3` with target `/tmp/opencode/p3-target` for the pre-fix, mutation and probe runs, then deleted both. The probe tests existed only in that copy.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git status --short && git diff --stat && git diff | sha256sum` before and after. Both show the same six modified files, `6 files changed, 475 insertions(+), 33 deletions(-)`, and diff sha256 `3b579d642afcae5623ea5d78cd4364a5be9e3ed88395633e949ebac90453838a`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro3-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 123 passed.
- `cargo fmt --all -- --check` returned exit 0.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro3-f323 cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0.
- `python3 scripts/prose_check.py` returned exit 0 over 2488 files. A direct `prose_check.scan` over the untracked plan returned 0 problems.
- The copy's pre-fix run returned 116 passed and 7 failed with the messages above, the axis swap returned 1 failed, the extent removal returned 2 failed, the guard-content mutation returned 1 failed, the `configure_stack` probe returned query true and show `Ok(1)`. The copy and its target directory are deleted.
