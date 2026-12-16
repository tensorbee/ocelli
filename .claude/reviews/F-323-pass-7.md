## F-323 review, pass 7

**Reviewed**: the uncommitted worktree at `ffe97ca9` (HEAD), branch `story/F-323`. Tracked diff `crates/ocelli-wasm/src/session.rs` plus the five `docs/sprints/*` intake rows, `6 files changed, 576 insertions(+), 33 deletions(-)`, diff sha256 `8b2370e6541086858ffdc315ff3727a450267363bf2266f48e84776f4331016f`, `session.rs` sha256 `2dd7606c9a6979d6dc212baa7173d09fd893e4ba7bab5734edf92ee3a2bf4146`, untracked plan `.claude/plans/F-323-design.md` sha256 `fb888cf0789737de2db12dcbfd908770cbac8c154549857e8fb5663385e6a84e`. The worktree was not modified: the same `git diff --stat` and the same diff sha256 were observed before and after the pass. All pre-fix, mutation and probe runs happened in throwaway copies under `/tmp/opencode` with targets outside the worktree, both deleted. No `git checkout`, `restore`, `reset`, `stash`, `clean`, `commit` or `push` was run.
**Author / reviewer**: the author is the agent that produced the uncommitted change. This pass is an independent reviewer and authored none of the reviewed material. Author identity cannot be established from the tree.
**Result**: 0 defects, 0 smells, 0 nitpicks.
**Pass line**: F-323, pass 7, 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- **Pass-6 D1** (the `accept_voi_lut` enable-0 comment at `session.rs:861-870`): resolved. The paragraph now states each state: an installed stage 2 item drops and its window returns, no item leaves stage 2 as it is, a matching entry that held a table loses it and its charge falls, a matching entry without one keeps its charge, an absent or replaced entry is untouched, and a matching entry becomes most recently used. I reproduced the state it describes: `PROBE with_table=112 after_restore=112 stage2_has_table=false after_disable=16` and `PROBE repeat_before=16 repeat_after=16 events_len=16` (the ring's 16-byte header, no `CacheEvent`, the same shape the existing tests assert with `drain(...).len() == 16`).
- **Pass-6 N1** (four consumer-map citations one line low): resolved. After the +5 line shift, `accept_voi_lut` is at `:886`, `keep_voi_lut` at `:961`, `show_resident` at `:1076`, `frame_resident` at `:1036`, the `displays_identity` check at `:895`, and `keep_voi_lut` ends at `:988`. Plan `:165-167`, `:243` and `:245-246` cite exactly those.
- **Pass-6 N2 was a false finding**: verified. `docs/lld/viewport.md:326-329` reads "The render session's `accept_voi_lut` installs a wire only for the displayed commit, by index, epoch and content, keeps the table on that frame's cache entry, reinstalls it on a resident show and drops the installed table at every commit and at a show of a frame without one." The quoted sentence's last words are on line 329, so the plan's `:70` range is exact.
- **Pass-6 N3** (out-of-scope wording): resolved. Plan `:157-158`, `:207-208` and `:421-425` now restrict the no-op to a repeated identical accept, including a repeated identical VOI LUT accept with enable 1. I confirmed the distinction it draws: after a same-content prefetch a fresh enable-1 accept with a different table does reach the cache arm and attaches (`with_table=112 after_prefetch=16 after_new_table=112 entry_table=true`, pass-6's probe, consistent with `is_resident` matching the same content and extent).
- **Pass-6 N4** (four test comments claiming "own pixels"): resolved. `session.rs:5299`, `:5428-5429`, `:6366-6367` and `:6797-6798` now say the replacement keeps its own content id and extent, and where asserted that the mask or table is not charged to it.
- **Question 1, every write route**: the only two routes that remove an entry and reinsert it with a label, mask or table are the mask arm (`session.rs:825-840`) and `keep_voi_lut` (`:961-988`). Both gate on `ImageCache::is_resident` (`crates/ocelli-cache/src/image.rs:934-943`), which compares content id and both axes through `Lru::peek`. No missed route: `cache_frame` (`:491`) and `cache_committed_frame` (`:666`) insert their own content and extent, `show_resident`'s stale arm (`:1140`) is F-224's removal, `release_frame` (`:1196`) and `release_series` only remove, `configure_stack` (`:374`) keeps the cache and clears the display through `clear_selected_source` (`:513`), the flag-only mask path (`:767-773`) returns before the cache arm, the wire-form mask disable uses the mask arm, the VOI LUT disable (`:906`) uses `keep_voi_lut`, and `restore_snapshot` (`:1545`) uses `keep_voi_lut`. `set_mask` on a cached frame is only `:834`, `set_voi_lut` only `:983`. No other crate touches `ImageCache<CommittedFrame>`.
- **Question 2, legitimate callers**: none silently loses an attach. `accept_voi_lut` checks `displays_identity` first (`:895`, predicate `:692-703`), so index, epoch and content already match the adopted payload. `restore_snapshot` reaches `keep_voi_lut` only when `restore_bound` returns `kept = Some`, which happens only when the snapshot's bound triple equals `displayed_identity` (`:1518`, `:1527`, `crates/ocelli-viewport/src/commands.rs:612-629`). The enable-0 path also passes that guard. No cache charge and no drawn pixel changes on either path. The new guard's refusal arms are reachable only from a direct call, which the two guard tests do.
- **Question 3, the tests fail on `ffe97ca9`**: with the two pre-fix bodies restored and all tests kept, 9 of 10 fail: the mask relabel, the VOI relabel, the mask disable and the snapshot restore at "the replacement was relabelled as the displayed frame", the same-content extent at 105 vs 16, the VOI transposed at 128 vs 32, the VOI disable on the relabel, and both guard tests at 112 vs 16 and 128 vs 32. The non-square test passes on `ffe97ca9` and goes red only under the axis swap (32 vs 121), which is exactly what the plan's mutation proof says.
- **Earlier findings**: pass-1 D1, S1, S2, N1-N5, pass-2 D1, S1, N1-N4, pass-3 D1, N1-N4, pass-4 D1, N1-N3, pass-5 D1, S1, N1, N2 and pass-6 D1, N1, N3, N4 are closed. The `configure_stack` row is also pinned by the existing `a_stack_change_keeps_the_cache_and_the_epoch_gates_it` (`session.rs:4578-4595`), green in this pass's suite.
- **Out-of-scope gap**: the description at plan `:420-426` is accurate. `cache_frame` builds a fresh `CommittedFrame` (`session.rs:490-491`, `crates/ocelli-cache/src/image.rs:431-437`) with no mask and no table, a repeated identical accept returns before the cache arm, and a later `show_resident` restores neither (`session.rs:1116-1136`). I do not count it against this story, per the task.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro7-f323 cargo test -p ocelli-wasm -j 3 --lib` | worktree, uncommitted diff | now | exit 0, 125 passed |
| `cargo fmt --all -- --check` | worktree | now | exit 0 |
| `... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` | worktree | now | exit 0 |
| `python3 scripts/prose_check.py` | worktree | now | exit 0, 2488 files clean |
| `prose_check.scan` on the untracked plan | plan | now | 0 problems |
| `python3 scripts/backlog_check.py` | worktree | now | exit 0, 346 F-IDs, 262 done |
| `python3 scripts/deviation_check.py` | worktree | now | exit 0, 39 deviations |
| copy, base run | `/tmp` copy | now | exit 0, 125 passed |
| copy, pre-fix bodies restored (new tests kept) | `/tmp` copy | now | exit 101, 116 passed, 9 failed: mask relabel, same-content extent 105 vs 16, mask disable relabel, snapshot relabel, VOI transposed 128 vs 32, VOI relabel, VOI disable relabel, guard content 112 vs 16, guard index 128 vs 32 |
| copy, axes swapped in both arms | `/tmp` copy | now | exit 101, 123 passed, 2 failed: non-square 32 vs 121, VOI transposed 128 vs 32 |
| copy, extent removed from `is_resident` | `/tmp` copy | now | exit 101, 122 passed, 3 failed: same-content extent 105 vs 16, VOI transposed on `!frame_resident(0, epoch, C0, 2, 4)`, `residency_is_not_a_use` |
| copy, guard content half ignored | `/tmp` copy | now | exit 101, 124 passed, 1 failed: guard content 112 vs 16 |
| copy, guard index half dropped | `/tmp` copy | now | exit 101, 124 passed, 1 failed: guard index 128 vs 32 |
| copy, probe: table-less restore, then enable 0, then a repeat | `/tmp` copy | now | `PROBE with_table=112 after_restore=112 stage2_has_table=false after_disable=16`, `PROBE repeat_before=16 repeat_after=16 events_len=16` |
| copy, probe: recency of the accepted entry against a control | `/tmp` copy | now | `PROBE control a=false b=true c=true` (budget 32, the first-inserted entry evicted first), `PROBE with_accept used_before=48 used_after=144 a=true b=false c=false` (budget 120, the accepted entry survives and the two later inserts are evicted) |
| `git diff \| sha256sum` and `git diff --stat` before and after | worktree | now | both `8b2370e6...` and `6 files changed, 576 insertions(+), 33 deletions(-)` |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- Both write arms are gated correctly. The mask arm (`:825-840`) builds `CommittedSource { ContentId(content), displayed.columns, displayed.rows }` from the adopted payload and calls `is_resident` before the remove. `keep_voi_lut` (`:961-988`) filters `adopted_payload` on index and content, takes the extent from that payload, gates on `is_resident`, and only then removes and reinserts under `ContentId(content)`. `is_resident` is exact in content id, columns and rows and reads through `Lru::peek` (`crates/ocelli-cache/src/image.rs:934-943`).
- Every write route was traced and none relabels by key alone. The routes named in Question 1 are the complete set.
- Question 2: no legitimate caller loses an attach. The restore's kept path runs only on a full-triple match, `accept_voi_lut` pre-checks `displays_identity`, and the enable-0 path passes the same guard. The only state where an enable-0 call changes the entry's charge is stage 2 empty with the entry holding a table, which is correct behaviour and is now described accurately.
- Question 3: the pre-fix bodies reproduce `ffe97ca9`'s two functions and 9 of the 10 tests go red with the stated messages. The axis swap, the extent removal, both guard halves and both single-arm transposes each fail exactly the tests the plan names. The non-square test is discriminating against its stated wrong implementation (the axis swap), not against the pre-fix body, which the plan does not claim.
- The plan's mutation proof covers all ten tests: axis swap (non-square, VOI transposed), extent removal (same-content extent, VOI transposed), pre-fix bodies (both relabel tests, both disables, snapshot restore, VOI transposed), guard content half (guard content), guard index half (guard index).
- Plan quality: the normative quotations are verbatim at `docs/hld/06-memory-and-cache.md:20` (section 8), `docs/hld/17-cache-and-allocation.md:33` and `:39` (section 20), `docs/hld/26-differentiating-capabilities.md:80` (section 31, heading at `:59`), `docs/lld/cache.md:522-524` and `:548-555`, `docs/lld/public-api.md:126-128`, `docs/lld/viewport.md:326-329`, `docs/hld/22-testing-and-tolerance.md:50` (section 25.1), `docs/hld/24-agent-code-standards.md:47-48` and `:60` (27.2 and 27.3), `CLAUDE.md:20-21`, `docs/hld/B-parity-surface.md:27`, and the `allocation.json` notes. The `ffe97ca9` citations `:818` and `:934` are the two `frames.remove` lines at the base commit. AC1-AC10 each name an observable test and a rejected wrong implementation. The three tier rows are present, `fixture` is not applicable with the PS3.3 C.9.2 and C.11.2 reason, parity is "none" with the reason, deviations is "None", and the LLD and user-docs impact sections are accurate: `docs/lld/viewport.md:326-329` is named for `/complete-feature` step 9, `docs/lld/public-api.md:126-128` needs no new prose, `docs/lld/cache.md` needs no change, and `README.md:149`, `examples/folder-viewer/src/use.html:440` and `:444` and `more.html` are consistent with the restored behaviour.
- No `unsafe`, no new `as` cast, no em-dash or prose semicolon in the added comments or the plan. `prose_check` is clean over 2488 files and the untracked plan scans with 0 problems.
- The intake rows match F-322's convention, sprint S53.1 is 2 stories and 4 engineer-weeks, `allocation.json` is valid with 346 stories and F-323 carries sprint S53.1, 1w, Rust, M23, depends on E17.8 and F-301, and the operator decision text matches the plan's transcription.

## Limitations and handoff

- No GPU, oracle, wasm32 target, browser or the other feature builds (conformance-worker, waveform-worker, render-worker, mpeg2-worker, decode-worker, volume-worker). I ran the default lib suite, fmt, clippy, the prose check, the backlog and deviation checks, and the copy mutations and probes. The plan's final set names `cargo test --workspace` and the feature builds, which this pass did not run.
- The plan's out-of-scope paragraph says "Filed separately" at `:428`, no F-ID row for that gap exists in `docs/sprints/allocation.json` or `BACKLOG.md`, so the note records a follow-up intent rather than a filed row. Per the task this is outside this story and is not counted.
- This is a bounded clean review of the changed material, not completion or sprint readiness. `/complete-feature` still needs `/verify` at the current tree, the LLD sentence update at `docs/lld/viewport.md:326-329`, and the full gate set.
- I did not write `.claude/reviews/F-323-...` because this task is read-only and forbids tracked edits.

# REPORT

**Result**: 0 defects, 0 smells, 0 nitpicks. The pass-6 findings are resolved: D1's enable-0 comment now matches the code in every state I exercised (probe 112 to 16 for a table the entry held, 16 to 16 with no event on a repeat), N1's citations match the file after the +5 line shift, N2 was a false finding because the `docs/lld/viewport.md` quote ends on line 329, N3's out-of-scope wording is now restricted to a repeated identical accept, and N4's four test comments say content id and extent. The code fix is complete on every write route I traced, both arms use the content-and-extent residency check, no legitimate caller loses an attach, and all ten tests are discriminating exactly as the plan's mutation proof says. The out-of-scope same-content prefetch gap is described accurately and is not counted against this story.

**Files I changed**: none tracked. I created `/tmp/opencode/f323-p7` and `/tmp/opencode/f323-p7b` as copies of the worktree with `/tmp/opencode/p7-target` and `/tmp/opencode/p7b-target` for the pre-fix, mutation and probe runs, then deleted all four (`ls` exits 2). The probe tests existed only in those copies. I did not write `.claude/reviews/F-323-...` because the task forbids tracked edits. The worktree is unchanged.

**Commands that prove it**:
- `cd /data/projects/ocelli-wt/f323 && git diff --stat && git diff | sha256sum && sha256sum crates/ocelli-wasm/src/session.rs .claude/plans/F-323-design.md` before and after: both `6 files changed, 576 insertions(+), 33 deletions(-)`, diff `8b2370e6...`, `session.rs` `2dd7606c...`, plan `fb888cf0...`.
- `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro7-f323 cargo test -p ocelli-wasm -j 3 --lib` returned exit 0 with 125 passed.
- `cargo fmt --all -- --check` returned exit 0. `... cargo clippy -p ocelli-wasm --all-targets -j 3 -- -D warnings` returned exit 0.
- `python3 scripts/prose_check.py` returned exit 0 over 2488 files. The plan scan returned 0 problems. `backlog_check` returned exit 0 with 346 F-IDs and 262 done, `deviation_check` returned exit 0 with 39 deviations.
- The copy's base run returned 125 passed. The pre-fix run returned 116 passed and 9 failed. The axis swap returned 2 failed (32 vs 121, 128 vs 32). The extent removal returned 3 failed (105 vs 16, the `frame_resident(2, 4)` assertion, and `residency_is_not_a_use`). The guard-content mutation returned 1 failed (112 vs 16). The guard-index mutation returned 1 failed (128 vs 32).
- The probes printed `PROBE with_table=112 after_restore=112 stage2_has_table=false after_disable=16`, `PROBE repeat_before=16 repeat_after=16 events_len=16`, `PROBE control a=false b=true c=true` and `PROBE with_accept used_before=48 used_after=144 a=true b=false c=false`. All copies and their target directories are deleted.
