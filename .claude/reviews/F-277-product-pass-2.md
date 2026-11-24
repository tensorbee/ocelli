# F-277 review, product pass 2

**Reviewed**: commit 247a9239 on work/f-277-glm-s49, fix round `git diff HEAD~1`, whole product change `git diff 69f318b7 HEAD`, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f277, `git write-tree` 0e5e0c9deaa46bb7771ef6496419b0ab4cd65628 at start and at end. Untracked `node_modules` present before the pass and not reviewed.
**Author / reviewer**: implementer another model (GLM), reviewer Claude Opus 5.5 as an independent subagent. No authorship of the reviewed material.
**Result**: 2 defects, 1 smell, 2 nitpicks

## Disposition of pass 1

| Pass 1 | State | Evidence |
|---|---|---|
| D1 pixel-pipeline LLD stale | closed, with a new adjacent defect (D2 below) | pixel-pipeline.md:250 to 259 now names `auto_window_frame`, its stride, the 2^20 reservation (`sample_budget(1) * 1`, auto_window.rs:238) and `FrameRead`. :283 to :287 restate the pool term as the series rounds' half of `2 * P * 4 MiB` |
| D2 serve.rs AC6 test | closed | The doc at serve.rs:7858 to 7867 now says the short cases pin the upstream decode refusal (`index_native_value` in `decode_frame`, preview.rs:2341 and :2361), which is true. Ma (FrameRead early return disabled) turns preview.rs `file_window_of_refusals_keep_the_page_tokens` red and leaves the serve test green, as the doc now states. Mb (padding refusal dropped) turns both red, so the serve test's padding case does reach the F-277 branch. The direct test carries the FrameRead mapping and goes red on it. That is enough: the mapping is a pure function of `file_window_of`'s inputs and no route reaches it with a short buffer |
| D3 unpack_strided doc | closed | stored_pixel.rs:365 to 369 names the one product call site, auto_window.rs:766, confirmed by grep. The other calls are the module's own tests |
| S1 cache.md condition | closed | cache.md:230 to 233 states the condition and that AC10 carries it, no number added. Matches the operator text at plan line 415 |
| N1 to N5 | addressed | N1 and N2 docs and the rename to `add_frame_pool_of_one_reservation_never_grows`. N3 "monochrome" in README.md:367 and use.html:278. N4 more.html:477 "over unpacked samples". N5 recorded at preview.rs:1664 to 1666 |

## The remote route

- At or below the cap, byte identical. Reviewer scratch test (copied in, run, removed) staged and decoded through `StagedDecode` and compared the recorded centre and width bits with the pre-change route, `description.unpack` then `auto_window` over the whole slice. 1024 by 1024 16-bit, Bits Stored 12, rescale 1 and -1024, pseudo-random: Percentile, counted 1,048,310, equal bits. The committed 2 by 2 fixture is also at the cap's lower side.
- Above the cap, byte identical to the old route and to the local route's provider for the same bytes with no padding. 1025 by 1024 16-bit: stride 2, counted 524,666, equal. 17 by 61681 = 2^20 + 1 samples, even 100 and odd 4000: Constant 100, counted 524,289, equal, where a read of every sample would give a Percentile pair. Signed 12 in 16 with junk high bits, slope 2 intercept -7, 1,100,000 samples: equal. 8-bit 1,100,000 samples: equal. The provider is the same `auto_window_frame` with the same `ByteOrder::LittleEndian` the local route passes (preview.rs:1668 to 1673).
- One input differs from the local route and predates F-277: the remote route passes no padding (remote.rs:1116 to 1123 pass `None`, and remote.rs reads no Pixel Padding Value anywhere), while the local route passes the file's padding range. For a no-window file with Pixel Padding Value the two routes show different windows for the same bytes. The S48 code also passed `None`. Not counted, raised for the coordinator under Limitations.
- `as` casts: none in any added line of the whole product range. No `#[allow]` added. Clippy -D warnings green on ocelli-wasm default and decode-worker with all targets, and ocelli-pixel on wasm32. The test's float comparisons use `to_bits` for equality and plain `>` and `<` for the span check, which clippy accepts.
- The new test, remote_independent.rs:971. Its independent values are the f32 bytes of 100, 200, 300, 400 (0x42C80000, 0x43480000, 0x43960000, 0x43C80000, checked by hand), the nearest ranks `ceil(4 / 100) = 1` and `ceil(396 / 100) = 4` giving low 100 and high 400, counted 4, and the record's LINEAR_EXACT, source 1 and index 0xFFFFFFFF. Centre and width are compared with the library's own output, since the search in `finish` is not hand-computable at reasonable cost, and the library has its own fixtures. R1 byte order, R3 stride and R4 rescale all go red. R2, reverting to the old route, stays green (N1 below).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-pixel` | tree 0e5e0c9d | now | 0, 200 passed |
| `bin/ocelli.sh test ocelli-folder-viewer` | tree 0e5e0c9d | now | 0, 590 passed |
| `cargo test -p ocelli-wasm` | tree 0e5e0c9d | now | 0, 74 passed |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | tree 0e5e0c9d | now | 0, 41 passed incl. remote_independent 11 |
| `cargo clippy -p ocelli-pixel -p ocelli-folder-viewer --all-targets -- -D warnings` | tree 0e5e0c9d | now | 0 |
| `cargo clippy -p ocelli-wasm --all-targets -- -D warnings` | tree 0e5e0c9d | now | 0 |
| `cargo clippy -p ocelli-wasm --all-targets --no-default-features --features decode-worker -- -D warnings` | tree 0e5e0c9d | now | 0 |
| `cargo clippy -p ocelli-pixel --target wasm32-unknown-unknown -- -D warnings` | tree 0e5e0c9d | now | 0 |
| `cargo fmt --all -- --check` | tree 0e5e0c9d | now | 0 |
| `(cd tools/bench && node --test tests/viewer_work_test.mjs tests/viewer_auto_window_peak_test.mjs)` | tree 0e5e0c9d | now | 0 |
| `python3 scripts/prose_check.py` | tree 0e5e0c9d | now | 0 |
| `bin/ocelli.sh wasm-decode` | tree 0e5e0c9d, target-f277-wasm | now | 0, pkg-decode/ocelli_wasm_bg.wasm 2,411,038 bytes |
| `bin/ocelli.sh gate wasm` | tree 0e5e0c9d, target-f277-wasm | now | 0, ALL GREEN. decode 2,411,038 against baseline 2,410,896, +142 bytes, +0.006 percent, ceiling 2,531,440 (5 percent). Render 2,216,647 (ceiling 2,317,649), video 3,087,206 (ceiling 3,090,962), mpeg2 3,177,941. The FAIL lines in the log are the path scanner's own negative self-tests |
| reviewer remote equivalence test, 5 frames | scratch file copied in, release run, removed | now | 0, all bits equal |
| reviewer timing, 1024 by 1024 16-bit, 20 calls x 3 | same scratch file, release, darwin arm64 | now | `auto_window` over the unpacked slice 18.5 to 18.9 ms per call, `auto_window_frame` over the bytes 21.5 to 21.6 ms per call |
| mutation table below | copy aside, perl edit, narrowest test, copy back, cmp | now | see table |
| `git diff --quiet HEAD` at end | worktree | now | 0 |

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f277, wasm32 builds target-f277-wasm.

## Mutation table

| ID | Site | Mutation | Narrowest test | Result |
|---|---|---|---|---|
| R1 | remote.rs:1121 | `ByteOrder::LittleEndian` to `BigEndian` | remote_independent | red: recorded centre differs from the provider's |
| R2 | remote.rs:1111 | revert to `auto_window(&staged.stored_scratch, &transform, None)` | remote_independent | GREEN (N1) |
| R3 | auto_window.rs:764 | stride `count.div_ceil(CAP) + 1` | remote_independent | red: counted 2, expected 4 |
| R4 | remote.rs:1108 | auto window rescale intercept replaced by slope | remote_independent | red: recorded centre differs |
| Ma | preview.rs:1674 | FrameRead early return disabled | folder-viewer lib `refusals_keep_the_page_tokens` | red: file_window_of test. Green: serve test, as its doc now says |
| Mb | preview.rs:1681 | padding refusal dropped, `frame.map_err(..)` alone | same | red: both tests |

All copies restored and compared with cmp. No orig file left.

## Defects

### D1, the coordinator correction claims a bound the remote change does not add
**Where**: .claude/plans/F-277-design.md:1735, and the commit subject of 247a9239 "bound the remote route's window"
**Trigger**: read remote.rs:1020 to 1083 beside the change.
**Expected**: a true statement of what routing the remote window through the frame provider changes.
**Actual**: "The remote route therefore shares this story's bound." The remote route still unpacks the whole frame into `stored_scratch` (remote.rs:1036 to 1046, sized `stored_count` at :731) because `write_modality_samples` and the colour transform read it. Before the change the window was `auto_window` over that same slice, a pool of one reserved at 2^20 values, so the window already materialised nothing beyond its pool. The change is memory neutral. F-277's bound is the folder viewer process's resident set term `2 * P * 4 MiB`, and the remote route runs in the browser decode worker, outside that process. In neither reading does the remote route newly share a bound.
**Smallest regression**: none in code. The claim is falsified by reading remote.rs:731 and :1044 against the old line `auto_window(&staged.stored_scratch, ..)`.
**Smallest fix**: say that the remote route's per-image window reads the stored scratch the route already holds for its samples, so it materialises nothing for the window, and that F-277 leaves it outside its bound. With S1's fix this sentence is all that changes in the plan.

### D2, the pixel pipeline LLD still says the folder viewer is the one caller
**Where**: docs/lld/pixel-pipeline.md:261, beside the rewritten bullet at :250 to :259
**Trigger**: `grep -rn auto_window_frame crates/ocelli-wasm/src` hits remote.rs:79 and :1111.
**Expected**: the section that F-277 rewrote names every caller of the automatic window.
**Actual**: "The folder viewer is the one caller today." The remote decode route in `crates/ocelli-wasm/src/remote.rs` is a second per-image caller, of `auto_window` since S48 and of `auto_window_frame` since this fix round, and no LLD names the remote route's automatic window at all (`grep -rn -i "automatic window" docs/lld` finds only cache.md and pixel-pipeline.md, neither about the remote route).
**Smallest fix**: name the remote decode route as the other per-image caller in the bullet, with its `None` padding, and make :261 say the folder viewer is the one series window caller.

## Smells

### S1, the remote window now decodes the frame twice for the same result
**Where**: crates/ocelli-wasm/src/remote.rs:1111 to 1125
**Failure mechanism**: the remote route unpacks every sample into `stored_scratch` at :1036 and then `auto_window_frame` reads, masks and sign-extends up to 2^20 of them again from `frame_bytes`, where the old call read the already unpacked values. Measured natively in release on 1024 by 1024 16-bit: 18.5 to 18.9 ms per call before, 21.5 to 21.6 ms after, about 2.8 ms or 15 percent more per no-window remote frame, for bit-identical output and no memory change. The decode module also grew 142 bytes. Against the floor that a departure must be measurably better and must not slow anything, this is a slowdown with no gain, and the next story to touch the route inherits a second unpack it has to reason about.
**Smallest fix**: restore `auto_window(&staged.stored_scratch, &transform, None)` with a comment that the stored scratch is already held for the samples. Keep the new test, which is green on both routes (R2) and still pins that the record carries the library's window.

## Nitpicks

- N1, remote_independent.rs:971 `independent_no_window_auto_window_is_the_frame_providers` and its doc at :962 to :970 say the route reads through `auto_window_frame`, but R2 shows the test cannot tell that route from the old one. By AC3 no value test can, so the name overstates. It does pin the record against the library window, and R1, R3 and R4 go red.
- N2, remote.rs:1106 to 1110 "so the window materialises nothing proportional to the frame beyond the pool" is true, and was as true before the change, which the comment does not say. Disappears with S1's fix.

## Verified clean

- Every new or changed sentence in README.md:367, use.html:278, more.html:477, cache.md:221 to 237 and pixel-pipeline.md:250 to 259 and :283 to :287 checked against the code: the 2^20 reservation, the stride rule, `FrameRead`, the monochrome qualifier, the conditional operator answer and the series rounds' half of `2 * P * 4 MiB`. Only pixel-pipeline.md:261 (D2) is false.
- The coordinator correction's other sentences: the Scope item's claim was true at design time (plan approved bcb40b67 on 2026-11-14, `auto_window` entered remote.rs at 11ff810a on 2026-11-23, the S48 integration), the test exists, and `bin/ocelli.sh gate wasm` re-measures the decode module (2,411,038 above).
- `auto_window_frame` cannot refuse where the old route succeeded: `unpack` (stored_pixel.rs:326 to 352) and `unpack_strided` check the same `!=` source length on the same bytes and description, so a `FrameRead` mapped to `Attribute` is unreachable after a successful unpack.

## Limitations and handoff

- Out of the diff, for the coordinator: the remote route ignores Pixel Padding Value, PS3.3 C.7.5.1.1.2, for its automatic window, while the local route leaves the padding range out. Same bytes, different windows on the two routes for a padded no-window file. Predates F-277.
- Timing is native release on darwin arm64, not wasm in a browser, and is relative only.
- AC1, AC2 and AC10 remain deferred by operator ruling and were not run. No GPU, browser or corpus path exercised.
- The video module is 3,756 bytes under its ceiling. It does not link remote.rs, so it is not this story's, but it is close.
- Next: remediate D1, D2 and S1, then a fresh independent pass.

**Counts**: F-277 product pass 2, 2 defects, 1 smell, 2 nitpicks. Verdict: not clean.
