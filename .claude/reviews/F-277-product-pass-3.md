# F-277 review, product pass 3

**Reviewed**: commit a728b0a2 on work/f-277-glm-s49, fix round 2 `git diff HEAD~1`, whole product change `git diff 69f318b7 HEAD`, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f277. `git write-tree` df84a2e1155e03c257d348fb7a73c81b5894d636 at start and at end. Untracked `node_modules` present before the pass and not reviewed.
**Author / reviewer**: implementer GLM, plan section by the coordinator, reviewer Claude Opus 5.5 as an independent subagent. No authorship of the reviewed material.
**Result**: 1 defect, 0 smells, 2 nitpicks

## Disposition of pass 2

| Pass 2 | State | Evidence |
|---|---|---|
| D1 plan claims a bound the remote change does not add | closed | plan lines 1730 to 1739 now say the remote window reads the frame already unpacked into `stored_scratch` with the same 2^20 pool, that the scratch is the decode worker's own buffer outside the folder viewer's resident bound, and that this story's bound neither applies to it nor changes it. Checked: `stored_scratch` is sized `stored_count` at remote.rs:731 and filled by `unpack` at :1036 to :1046 before the window at :1108, `remote` is compiled only under `decode-worker` (lib.rs:77 to 78), and the pool is `Vec::<f32>::with_capacity(sample_budget(1) * 1)`, auto_window.rs:238. The commit subject of 247a9239 is history and is not rewritten |
| D2 pixel-pipeline.md "the one caller" | closed | :261 now says the folder viewer is the one caller of `auto_window_frame`. A grep of product sources finds only preview.rs:1667, the other hits being the library itself and tests. :262 to :263 name the remote route's `auto_window` over the decode worker's stored scratch, true by remote.rs:1108. It does not name the `None` padding, which pass 2 suggested but which no sentence now contradicts |
| S1 remote window decodes twice | closed | remote.rs:1108 is `auto_window(&staged.stored_scratch, &transform, None)`, the import is back to `auto_window`, and `git diff HEAD~2 -- crates/ocelli-wasm/src/remote.rs` and `git diff 69f318b7 HEAD -- crates/ocelli-wasm/src/remote.rs` are both exactly two added comment lines at :1103 to :1104. Decode module back to 2,410,889 bytes, 7 under the recorded 2,410,896 |
| N1 test name overstated the provider route | addressed, new overstatement N1 below | renamed `independent_no_window_records_the_hand_derived_window` with its doc rewritten |
| N2 remote comment | replaced by a new comment that is false, D1 below | |

## Defects

### D1, the restored remote comment says the window materialises nothing
**Where**: crates/ocelli-wasm/src/remote.rs:1103 to 1104, the only line of the whole product diff in remote.rs
**Trigger**: read `auto_window` at auto_window.rs:717 to 726 and `AutoWindowPool::new` at :228 to :244.
**Expected**: a true statement of what the per-image window holds. The plan section beside this fix says it correctly, "with the same 2^20 pool".
**Actual**: "The stored scratch is already unpacked for the samples, so the window reads it and materialises nothing for itself." `auto_window` builds `AutoWindowPool::new(1)`, which reserves `Vec::<f32>::with_capacity(2^20)`, 4 MiB, on every call and whatever the frame size, including the 4-sample fixture. The window therefore materialises a 4 MiB pool for itself on each no-window remote frame. Pass 2's N2 had the true form, "nothing proportional to the frame beyond the pool", and this round dropped the qualifier. The comment also contradicts the plan's own rewritten sentence.
**Consumers**: the next reader of the decode worker's memory, which is exactly what this comment is about. No code consumer.
**Smallest fix**: "so the window reads it and materialises only its own pool of at most 2^20 values, nothing proportional to the frame." Or delete the second clause.

## Smells

None.

## Nitpicks

- N1, remote_independent.rs:962 and :972. The name `independent_no_window_records_the_hand_derived_window` and the doc's first sentence say the record equals the hand-derived window. The record carries centre and width only, and those are compared with the library's own output at :1052 to :1061. The hand-derived figures, low 100, high 400, Percentile and counted 4, are asserted on the library call, not on the record. The doc's third sentence states this truthfully, so the name alone overstates. A name such as `independent_no_window_records_the_libraries_window` would match.
- N2, plan line 1736 "decoded the frame twice". The codec decode ran once in both routes (`decode_frame` at remote.rs:1021). What ran twice was the unpack, the mask and sign extension. "unpacked the frame's samples twice" is the exact form.

## Composition and final read

- Whole diff read in the microscope's order: auto_window.rs, stored_pixel.rs, lib.rs, preview.rs, serve.rs tests, remote.rs, remote_independent.rs, the docs and the bench tool. No `as` cast in any added line, no `#[allow]` added. `unpack_strided`'s index arithmetic is bounded by the checked `sample_count * bytes_per_sample`. The stride docs at stored_pixel.rs:365 to 369 still name the one product call site truthfully after the remote revert.
- preview.rs ordering challenge: an unreadable padding with a short source refuses `Decode`, as before. A non-finite padding would now be checked ahead of the length, giving `Window` where the old unpack gave `Decode`, but `stored_range` (preview.rs:1607 to 1622) only builds bounds from 16-bit integers through `exact_bound`, so a non-finite range is unreachable from a file. Not counted.
- README.md, use.html, more.html, cache.md and benchmarks.md: unchanged since pass 2 and rechecked against the tree, including more.html:486's `auto_window_frame` argument order against auto_window.rs:748. None names the remote route, so the revert leaves none of them stale.

## Evidence

| Command | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh gate wasm` run 1 | tree df84a2e1, target-f277-wasm | now | 1, decode graph check read cargo's "Blocking waiting for file lock on package cache" as a crate name, because my `cargo test` held the lock. Environmental, rerun alone |
| `bin/ocelli.sh gate wasm` run 2 | tree df84a2e1, target-f277-wasm | now | 0, ALL GREEN. decode 2,410,889 bytes, baseline 2,410,896, ceiling 2,531,440. render 2,216,647 (ceiling 2,317,649), video 3,087,206 (ceiling 3,090,962), mpeg2 3,177,941. The FAIL path scan line is the scanner's own negative self-test |
| `cargo test -p ocelli-wasm` | tree df84a2e1, target-f277 | now | 0, 74 passed |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | tree df84a2e1 | now | 0, 41 passed, remote_independent 11 |
| `bin/ocelli.sh test ocelli-pixel` | tree df84a2e1 | now | 0, 200 passed |
| `bin/ocelli.sh test ocelli-folder-viewer` | tree df84a2e1 | now | 0, 590 passed |
| `cargo clippy -p ocelli-pixel -p ocelli-folder-viewer --all-targets -- -D warnings` | tree df84a2e1 | now | 0 |
| `cargo clippy -p ocelli-wasm --all-targets -- -D warnings` | tree df84a2e1 | now | 0 |
| `cargo clippy -p ocelli-wasm --all-targets --no-default-features --features decode-worker -- -D warnings` | tree df84a2e1 | now | 0 |
| `cargo clippy -p ocelli-pixel --target wasm32-unknown-unknown -- -D warnings` | tree df84a2e1 | now | 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features decode-worker -- -D warnings` | tree df84a2e1 | now | 0, two `unused_mut` warnings in vendor/openjph-core, not workspace code |
| `cargo fmt --all -- --check` | tree df84a2e1 | now | 0 |
| `python3 scripts/prose_check.py` | tree df84a2e1 | now | 0 |
| `git diff --quiet HEAD` at end | worktree | now | 0 |

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f277, wasm32 builds target-f277-wasm.

## Mutation table

Each on remote.rs, copy aside, perl edit, `cargo test -p ocelli-wasm --no-default-features --features decode-worker --test remote_independent independent_no_window`, copy back, cmp equal.

| ID | Site | Mutation | Result |
|---|---|---|---|
| M1 | remote.rs:1106 | rescale intercept replaced by slope | red at :1052, recorded centre differs from the library's |
| M2 | remote.rs:1108 | window over the first 2 samples of the scratch only | red at :1052 |
| M3 | remote.rs:1112 | `WINDOW_FN_LINEAR_EXACT` to `WINDOW_FN_LINEAR` | red at :1021, window_fn |

All restored, `git diff --quiet HEAD` 0.

## Limitations and handoff

- Pass 2's padding limitation stands: the remote route passes `None` padding where the local route passes the file's Pixel Padding Value range, PS3.3 C.7.5.1.1.2. Predates F-277, already routed to F-202 by commit fa713c9a.
- The wasm gate's decode graph check treats any cargo stderr line as a crate name, so a concurrent cargo holding the package lock fails it. Outside the diff, environmental here.
- AC1, AC2 and AC10 remain deferred by operator ruling and were not run. No GPU, browser or corpus path exercised.
- Next: fix D1, then a fresh independent pass.

**Counts**: F-277 product pass 3, 1 defect, 0 smells, 2 nitpicks. Verdict: not clean.
