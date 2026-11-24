# F-277 review, product pass 4

**Reviewed**: commit 3324d4ec on work/f-277-glm-s49, fix round 3 `git diff HEAD~1`, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f277. `git write-tree` 8ff569a3c33346049b9d64975f443eb4953ce83f at start and at end. Untracked `node_modules` present and not reviewed.
**Author / reviewer**: implementer GLM, fixes applied by the coordinator, reviewer Claude Opus 5.5 as an independent subagent. No authorship of the reviewed material.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Disposition of pass 3

| Pass 3 | State | Evidence |
|---|---|---|
| D1 remote comment says the window materialises nothing | closed | remote.rs:1103 to 1105 now say the window materialises only its own pool of at most 2^20 values, nothing proportional to the frame. Checked: `auto_window` (auto_window.rs:717 to 726) builds `AutoWindowPool::new(1)`, whose only allocation is `Vec::with_capacity(sample_budget(1) * 1)` at :238, and `sample_budget(1)` is `AUTO_WINDOW_SAMPLE_CAP / 1`, `1 << 20` at :23. `add_frame` pushes into that reserve and `finish` (:421 onward) selects in place with `select_nth_unstable_by`, so no further allocation proportional to the frame. The input is the borrowed `stored_scratch`. True as written |
| N1 test name and doc | closed | renamed `independent_no_window_records_the_library_window_hand_checked`. Doc: the record carries the library's window, true by the bit comparisons of offsets 20 and 24 against `provider.center` and `provider.width`. The library's window matches the hand derivation, true by the asserts of basis Percentile, counted 4, low 100.0 and high 400.0 by bits on the library call. The remaining doc sentences are unchanged from pass 3 and were true there. The name matches what the test asserts and the test passes under the new name |
| N2 plan "decoded the frame twice" | closed | plan line 1736 now says "unpacked the frame's samples twice", the exact form. The sentence is longer than the surrounding wrap, which is formatting and not a false claim |

`git grep` of tracked files outside `.claude/reviews` finds none of the three old phrasings.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Evidence

| Command | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | tree 8ff569a3, target-f277 | now | 0, 41 passed, remote_independent 11 including the renamed test |
| `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings` | tree 8ff569a3, target-f277 | now | 0 |
| `cargo fmt --all --check` | tree 8ff569a3 | now | 0 |
| `python3 scripts/prose_check.py` | tree 8ff569a3 | now | 0, voice rules clean over 2002 files |
| `git grep` of the three old phrasings, excluding `.claude/reviews` | tree 8ff569a3 | now | 1, no match |
| `git diff --quiet HEAD` at end | worktree | now | 0 |

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f277.

## Limitations

- Fix round 3 changes a comment, a test name and doc, and one plan sentence. No behaviour changed, so no mutation was run this pass. Pass 3's mutations M1 to M3 on remote.rs stand against unchanged code.
- The wasm gate was not rerun, since no compiled line changed. Pass 3 recorded it green at 2,410,889 bytes.
- The `None` padding on the remote route remains routed to F-202 and AC1, AC2 and AC10 remain deferred by operator ruling.

**Counts**: F-277 product pass 4, 0 defects, 0 smells, 0 nitpicks. Verdict: clean.
