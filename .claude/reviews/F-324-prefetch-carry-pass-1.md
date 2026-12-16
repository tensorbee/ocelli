# F-324 review, pass 1

**Reviewed**: the worktree of `/data/projects/ocelli-wt/f324` against `ffe97ca9`, unstaged paths `crates/ocelli-cache/src/image.rs` and `crates/ocelli-wasm/src/session.rs`, plus the untracked `.claude/plans/F-324-design.md`. The index tree is `f17632c3fff4608941a1f545da9c2e4882af04fb`, which is `ffe97ca9`'s tree, so the index holds none of this change and the review covers the worktree content only.
**Author / reviewer**: the author cannot be established from the worktree. The reviewer is this session, independent of the change and of the plan.
**Result**: 3 defects, 1 smell, 5 nitpicks.

## Acceptance challenged

- AC1 and AC2 were replayed on `ffe97ca9` and on the fixed worktree. Both halves of the `peek` match were challenged independently: removing the content comparison fails AC3 and the existing `frame_resident` content tests, removing the extent comparison fails AC3 and the existing extent tests. The charge was challenged by the remove-and-reinsert route, which fails AC4 on the lost `Displaced`, and by a budget exactly equal to the old charge, which fails a doubled charge.
- AC7 was challenged with the implementation the plan names as rejected: a `get`-based preserve in `cache_frame` (`if let FrameLookup::Hit(resident) = self.frames.get(&key, &source)`). It passes all 121 `ocelli-wasm` lib tests and changes observable behaviour, so AC7's rejected implementation is not rejected. This is D1.
- The carry branch's documented "nothing displayed changes" invariant was challenged with two wrong implementations, one setting `self.mask` to the prefetched entry's mask and one installing its table through `show_voi_lut`. Both pass all 121 tests. This is S1.
- The refused-insert case was challenged through the public caller: a 4 by 4 colour prefetch over a 105-byte budget with a resident masked entry. The fixed code leaves the entry resident (`used` 105, `resident_a` true, `Refused` only). The `get`-based preserve destroys it (`used` 0, `resident_a` false).
- The plan's reproducer numbers were replayed in a throwaway copy: on `ffe97ca9` the single-frame sequence reaches `used` 16 after the re-cache, not 32, and the two-frame sequence reaches 32. This is D2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f324 cargo test -p ocelli-wasm -j 3 --lib` | worktree `ffe97ca9` plus the diff | executed now | 121 passed, 0 failed |
| `CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-micro-f324 cargo test -p ocelli-cache -j 3` | worktree | executed now | 38 lib, 24 bricks, 4 budget, 3 content_id, 21 image_cache, 2 invariants, 10 shape, 13 telemetry, 0 doc, all passed |
| `cargo test -p ocelli-wasm -j 3` (all targets) | worktree | executed now | 121 lib, 5, 2 and 8 integration, all passed |
| `cargo clippy -p ocelli-cache --all-targets -- -D warnings` and `cargo clippy -p ocelli-wasm --all-targets -- -D warnings` | worktree | executed now | clean |
| `cargo fmt --all --check` | worktree | executed now | exit 0 |
| `python3 scripts/prose_check.py` | tracked files | executed now | OK over 2488 files. The untracked plan is outside `git ls-files`, so its text was scanned with the same `scan` function: clean |
| base tree `git archive ffe97ca9`, touched and rebuilt | `ffe97ca9` | executed now | 115 passed |
| mutation: carry block removed from `cache_frame` | fixed copy in `/tmp/opencode` | executed now | 116 passed, 5 failed: AC1, AC2, AC4, AC5, AC6, each at its post-show draw or charge assertion |
| mutation: content comparison removed from `peek` | fixed copy | executed now | AC3 fails on "the new samples alone, no inherited mask or table", plus an existing `frame_resident` content test |
| mutation: extent comparison removed from `peek` | fixed copy | executed now | AC3 fails on "one 1 by 1 sample alone, no inherited mask or table", plus an existing `frame_resident` extent test |
| mutation: remove, attach and reinsert instead of peek and insert | fixed copy | executed now | AC4 fails on "the re-admission displaces and neither evicts nor refuses" |
| mutation: `get`-based preserve | fixed copy | executed now | 121 passed. Case 1 (different content, same extent): `used` 16, `kinds` `[]`, no `Displaced`. Case 2 (refused 4 by 4 colour prefetch): `used` 0, `resident_a` false. The fixed code gives `kinds` `[2]` and `used` 105 with `resident_a` true |
| mutation: `self.mask = committed.mask_shared()` in the carry | fixed copy | executed now | 121 passed |
| mutation: `self.show_voi_lut(committed.voi_lut_shared())` in the carry | fixed copy | executed now | 121 passed |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker --lib` | fixed copy | executed now | 278 passed, one `dead_code` warning for `accept_mask_with_flag` |

## Defects

### D1, AC7's rejected implementation is not rejected

**Where**: `.claude/plans/F-324-design.md:172`, against `crates/ocelli-wasm/src/session.rs:511` and `crates/ocelli-cache/src/image.rs:1145`, `1173`.
**What**: AC7's "Wrong implementation rejected" column names "A `get`-based preserve, which ticks the entry and silently removes a stale one". The two tests it cites test `peek` itself. A preserve that calls `ImageCache::get` in `cache_frame` bypasses `peek`, so both `peek` tests still pass. The full `ocelli-wasm` lib suite passes with that preserve: 121 passed, 0 failed.
**Why it is wrong**: the plan claims an acceptance row rejects the implementation it names, and it does not. The behaviour differs observably. On a same-extent different-content re-cache the `get` route removes the resident entry silently and the insert reports no `Displaced` (`kinds` `[]`, against `[2]` for the fixed code). On a refused re-cache it removes the resident entry before the refusal, so the entry is destroyed (`used` 0, `resident_a` false) where the fixed code keeps it (`used` 105, `resident_a` true). `Lru::insert`'s rule that a refused insert changes nothing (`crates/ocelli-cache/src/lru.rs:168-170`) is defeated before the insert is reached. The plan's own compatibility sentence at line 120 says `Displaced` keeps its answer, which the `get` route breaks.
**Evidence**: the mutation above, run in `/tmp/opencode/f324-probe`: 121 passed. The two probe cases printed `case1 ... kinds=[] ...` and `case2 masked=105 used=0 ... resident_a=false`, against the fixed code's `case1 ... kinds=[2]` and `case2 masked=105 used=105 ... resident_a=true`.
**Scope and regression**: the code is correct today, so no consumer draws wrong. The gap is that no session test pins the query choice or the mismatched-re-cache event and refusal preservation. Smallest meaningful regression: a session test that a different-content same-extent `cache_frame` emits `Displaced`, and that a refused re-cache leaves the resident entry and emits only `Refused`.

### D2, the reproducer's `used` figures come from two different fixtures

**Where**: `.claude/plans/F-324-design.md:59-60`.
**What**: Step 2 says `frame_cache_pressure().used` is 105 after the mask accept. Step 3 says the same-content re-cache leaves the entry maskless and "`used` drops to 32". Steps 1 to 3 create one 2 by 2 frame, so the drop is 105 minus the 89-byte mask charge, which is 16. The 32 is only reachable with a second 16-byte frame in the cache, which steps 1 and 2 do not create, and which would make step 2's reading 121 rather than 105.
**Why it is wrong**: the plan's observed output at lines 79-84 includes a "control show", so the probe did have a control neighbour. The numbered steps omit it, so a reader following them observes 16, not 32. The two figures cannot both come from the sequence as written.
**Evidence**: replayed in the throwaway copy. On `ffe97ca9`, one 2 by 2 frame: `after accept used=105`, `after recache used=16`, `after show draw=[128, 128, 128, 128]`. Two frames: `two frames before recache used=121`, `two frames after recache used=32`. On the fixed tree the same two fixtures give 105 and 121.
**Scope and regression**: plan text only, no consumer. Smallest fix: change 32 to 16, or add the control neighbour prefetch to the steps and change step 2's 105 to 121.

### D3, the state table's refused-insert description is false

**Where**: `.claude/plans/F-324-design.md:139`, against `crates/ocelli-cache/src/lru.rs:181-184` and `168-170`.
**What**: The row says "A refused insert leaves the new value out and the old entry already displaced, exactly as `Lru::insert` does today." `Lru::insert` checks `would_admit` before it removes the previous value, so a refused insert leaves the old entry resident, with its previous value and its place in the eviction order. The plan's line 120 says the same thing correctly, so the row contradicts the plan.
**Why it is wrong**: the claim is false against the code it cites and against the plan's own compatibility sentence. The case is unreachable for a same-content same-extent re-cache, because the preserved value has the old entry's bytes and therefore admits wherever the old one did, but the refusal column still states the wrong behaviour.
**Evidence**: the refused 4 by 4 colour prefetch over a 105-byte budget with a resident masked 2 by 2 entry: the fixed code gives `used` 105, `resident_a` true, and `kinds` `[3]` only. The old entry is resident, not displaced.
**Scope and regression**: plan text only, unreachable case. Smallest fix: say the old entry stays resident and unchanged.

## Smells

### S1, the carry's "nothing displayed changes" invariant has no test

**Where**: `crates/ocelli-wasm/src/session.rs:427-429` (the documented invariant) and `499-514` (the carry branch). The existing `cache_frame_keeps_a_frame_without_touching_the_display` (`session.rs:4209`) uses a neighbour index, so it never reaches the carry.
**What**: two wrong implementations of the carry pass all 121 `ocelli-wasm` lib tests. Setting `self.mask = committed.mask_shared()` after the carry makes the session's mask the prefetched frame's mask while the displayed frame is another frame, so a later flag-only re-enable applies the wrong mask. Calling `self.show_voi_lut(committed.voi_lut_shared())` installs the prefetched frame's table over the displayed frame, so the displayed frame draws through another frame's table.
**Why it is wrong**: `cache_frame`'s doc comment says "Nothing displayed changes: the committed samples, the adopted payload, the mask, the VOI LUT item, the selection, the generation and the drawn bytes all stay, so nothing publishes" (`session.rs:427-429`). The new branch changes owned state, so the plan's acceptance inventory should carry a no-op-display control for it, and none of AC1 to AC6 draws or reads the displayed mask or table between the prefetch and the show.
**Evidence**: both mutations, run in `/tmp/opencode/f324-probe`, report 121 passed, 0 failed.
**Scope and regression**: the code is correct now. A future carry change that touches the session mask or the installed table would draw the displayed frame with another frame's presentation state and the suite would stay green. Smallest regression: extend `cache_frame_keeps_a_frame_without_touching_the_display` to prefetch the displayed frame's own key while a second frame is displayed, and assert the session mask, the installed table and the drawn bytes are unchanged.

## Nitpicks

- N1, `.claude/plans/F-324-design.md:140`: "`used` drops by the old mask and table charge" is exact only when the sample count is unchanged. For a different extent the samples charge also changes. AC3's extent variant goes from 105 plus the table charge to 4.
- N2, `.claude/plans/F-324-design.md:182`: "so the match predicate exists once" is not literally true. `ImageCache<CommittedFrame>::get` repeats the same content, columns and rows comparison at `crates/ocelli-cache/src/image.rs:920-924`, so `peek` and `get` hold two copies that can diverge.
- N3, `.claude/plans/F-324-design.md:156` and `158`: the table's "one `Rc` shared by the session and the entry" is not accurate. `accept_voi_lut` installs a deep clone of the `LutDescriptor` in the viewport (`session.rs:920`, `931-950`) and keeps the entry's `Rc` (`session.rs:921`), so the entry's `Rc` is the only holder. The mask's ownership sentence is accurate.
- N4, `crates/ocelli-wasm/src/session.rs:6380`: `accept_mask_with_flag` is dead code in the `video-worker` and `mpeg2-worker` test builds, which the gate's `test` arm runs. Observed: one `dead_code` warning. It does not fail the gate, and the decode and volume builds already print warnings.
- N5, `.claude/plans/F-324-design.md:251-252`: the LLD impact says `docs/lld/viewport.md` is already correct, but `docs/lld/viewport.md:696-700` is the paragraph that describes `cache_frame` and will stay silent about the carry. Name it beside `docs/lld/cache.md` and `docs/lld/public-api.md`.

## Verified clean

- Arithmetic and charge. `CommittedFrame::bytes` (`image.rs:513-529`) charges the samples, the mask's `heap_bytes` plus `size_of::<PresentationMask>()` plus `2 * size_of::<usize>()`, and the table's `entry_count() * 2 * size_of::<f32>()` plus `size_of::<LutDescriptor>()` plus `2 * size_of::<usize>()`, each saturating. Observed `size_of::<PresentationMask>()` 72, mask charge 89, table charge 96, `used` 105 and 112 on one frame, 121 on two. The carry clones the entry's `Rc` handles, so the new value's charge equals the old entry's. The old entry is released by `Lru::insert` and only one entry charges the shared allocation. No double charge, no undercharge.
- Events and eviction. The same-content re-cache emits exactly `Displaced` with the old masked bytes (`read_u64` at the first event's payload offset 48 equals `masked`), evicts nothing, refuses nothing, and leaves `used` and the band unchanged. `note_counters` ignores a displacement, so the counters are unchanged.
- Recency. `ImageCache::peek` (`image.rs:938-945`) reads through `Lru::peek` (`lru.rs:279-281`), which does not tick. The new cache test's third insert evicts the peeked entry, so the assertion discriminates a ticking read. `is_resident` (`image.rs:954-956`) is `peek().is_some()`, the same predicate, so every existing caller gets the same answer with no tick and no stale removal.
- The carry's placement. It runs after the ticket, length, viewport, epoch, stack key, shape and zero-budget checks (`session.rs:457-489`), so a refused frame never peeks. It leaves `adopted_payload`, `self.mask`, `self.mask_enabled`, `window_under_lut`, the raster, the generation, the selection and the readback untouched.
- The carried state's identity. The content id is the hash of the SOP Instance UID, the transfer syntax UID and the encoded bytes (`session.rs:1197-1213`), so a same content id is the same encoded bytes and the same stored samples. The mask is validated per axis against the displayed commit's extent at accept (`session.rs:824-826`), and the accept's cache arm rewrites the entry's content id to the accepted content, so the entry's mask and table always belong to the content id it holds. Under the documented content-id and extent contract the carry is correct for the mask and the table. The only inconsistent entry is one whose mask was attached while a refused commit left an older entry of another extent, and the extent comparison then blocks the carry, or, when the columns and rows match, the mask's pixel extent is still the same.
- The mask and table routes. A disabled mask is stored on the entry and charged (AC5), a non-displayed entry's state is carried (AC6), a snapshot restore reattaches the bound table through `keep_voi_lut`, and `configure_stack` keeps the cache and clears only the displayed mask and table. The folder viewer never calls `cache_frame`. Its commit path re-accepts the mask and the table (`examples/folder-viewer/src/render-worker.js:2052`, `2070`) and its resident show (`1663`) relies on the entry. The packaged worker's resident show re-accepts its kept wires (`packages/core/src/stack-render.worker.ts:916`, `918-921`) before `presentFrame` (`922`), so no shipped caller draws the lost state.
- Tests. On `ffe97ca9` the five state tests fail at their post-show draw or charge assertion. AC3 is a guard against a wrong fix, not a RED test, and the two cache tests cannot compile on the base because `peek` does not exist. Each half of the match is independently rejected. AC1 to AC9 pass on the worktree. The base tree has 115 tests, the worktree 121.
- Prose and boundary. No `unsafe`, no `as`, no em-dash or prose semicolon in the new comments or the plan. `cargo fmt --check` and clippy with `-D warnings` pass. The tier row has all three tiers, the LLD impact is stated, and the normative quotations at `docs/lld/viewport.md:326-329`, `docs/lld/public-api.md:843-850`, `docs/lld/cache.md:548-558`, `docs/lld/pixel-pipeline.md:1117`, `docs/hld/17-cache-and-allocation.md:20-29`, `image.rs:404-408`, `418-421`, `513-529` and the base `session.rs` citations are accurate.

## Limitations and handoff

- AC10 (the packaged worker test) was not run. The worker files are unchanged by this diff, and the cited test exists at `packages/core/src/stack-render.worker.test.ts:757`.
- AC11 (the folder viewer browser case) was not run. No browser or GPU was used in this pass.
- The plan is `**Status**: draft`, its header says Sprint S54 while `docs/sprints/CURRENT_SPRINT.md` is S53.1, and no F-324 row exists in the backlog or sprint plan. The open questions at `F-324-design.md:258-263` (sprint and ID, LLD correction ownership, defense in depth, duplicate-key stacks) are unresolved. This pass reviews the code and the plan text, not the design gate or sprint assignment.
- The mask's ownership is content-based, not presentation-state-based: an entry keeps the last accepted mask across `configure_stack`, and a resident show restores it even when the current stack's presentation state has none. This is F-247's existing rule, not introduced by F-324, and the plan's row 147 endorses it. It is worth the lead's attention if a stack can carry a different presentation state for the same content.
- The session trusts the caller's content id and extent. A caller that passes a content id with an extent or channel count the bytes do not have can reach the inconsistent entry described above. No shipped caller does this.
- A clean pass on this bounded material is not a design approval, a sprint assignment or completion evidence.
