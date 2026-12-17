# F-325 review, pass 3, session, cache and packaging

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`. HEAD is the WIP commit `2326a56a` and the index tree is `3f4a2dc99178c79f6b544fe1cbc03bb1a44101b0`, computed with `git write-tree` over a copy of the index because a verification run held `index.lock`. `git diff` against the index was empty, so no unstaged tracked path exists. Every probe and mutation ran in the copy `/tmp/claude-1000/s/417646698672/scratchpad/p3-session` (git link removed) with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-session` and `-j 2`. The worktree was not modified.

**Author / reviewer**: The F-325 implementer wrote the tree and its pass 1 and pass 2 remediations. This reviewer is an independent agent that wrote none of it. The probe tests below are not part of the tree.

**Result**: 1 defect, 2 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 2 S1, the stale-plane guard on the draw path.** The new test `a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane` (`crates/ocelli-wasm/src/session.rs:10278`) passes unmutated. With `plane.clear()` removed from `stash_plane` it is exactly the one failure (`150 passed; 1 failed`). Fixed.
- **AC8 and AC9, resident and u16 displays.** Removing `stash_plane` from `remember_u16_frame` fails both stale-plane tests. Removing it from `show_resident` fails `a_colour_cine_reuses_one_plane_across_shows_and_draws` and `a_stack_change_keeps_the_cache_and_the_epoch_gates_it`. Removing it from `clear_selected_source` fails six tests, including `clear_cpu_source_drops_the_committed_frame_and_the_drawn_bytes`. A cold u16 commit that materialises the plane fails `the_cold_u16_commit_draws_every_f32_commit_byte`.
- **AC10, the charge and the admission rule.** The charge `size_of::<Stored>() / 2` fails 2 cache tests and 25 session tests. A `compact_word` that compares values instead of bits, which admits negative zero, fails `compact_word_admits_exactly_the_u16_range` and `fallback_preserves_bits_and_order`. I derived the bias rule independently: every value whose `value + 2^23` lands in `[2^23, 2^23 + 65535]` has unit ULP there, so the bit difference is the integer. Everything else either fails the bit round trip or yields a bit difference above 65535. The rule is correct.
- **AC26, the F-323 and F-324 guarantees after the port.** The F-324 carry disabled fails 8 tests. The carry gated to the f32 arm only fails exactly the two `cache_frame_u16_keeps_the_resident_frames_*` tests, so the u16 arm is really exercised. The `keep_voi_lut` filter removed fails the two `keep_voi_lut_refuses_*` tests. The residency check in `keep_voi_lut` removed fails 4 tests. The residency check in the mask accept removed fails 3 tests. The mask accept body is byte-identical to `5b0ca350` apart from its line offset.
- **AC13, AC15 and AC17, the TypeScript routes.** `cacheFrame` forced to the f32 export fails `caches a prefetched u16 frame through cache_frame_u16`. `expectedWireBytes` that ignores the form fails 4 worker tests. `commitOwned` falling through to the f32 route fails 4 bulk and 2 worker tests. Removing the odd-length refusal fails exactly `refuses a u16 handoff whose length is not whole words before the copy`. Removing `warmStackDecoder(pool)` fails exactly the first-show warm test. Forcing `eager` fails 3 pool tests. Defaulting an absent form in the render worker fails exactly `refuses a frame with no sampleFormat rather than defaulting it to f32`.
- **AC16, the React key.** I compared the new `stackValueKey` and `displayValueKey` with the base `optionKey` composition by reading both. Field order, hole serialisation, symbol and non-enumerable own keys, and the nested window and pan keys give the same strings. The cache reuses a key only when every input it reads is `Object.is` equal and every validity bit is unchanged.
- **AC25, edited assertions.** The test-region removals in `session.rs` are the four `entry.samples()` to `restore_into` reads that AC25 names, with the expected values unchanged, plus a diff artefact where `last_frame_recovers_exact_wire_bytes` was inserted above `alloc_commit_and_a_duplicate_commit_keeps_the_accepted_bytes`, whose body is unchanged. `stack.mjs` changes only the profile glue markers. The `--memory` budget, the 16384-byte frame and the bounds are untouched.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache --lib -j 2` | copy of tree `3f4a2dc9` | executed now | `44 passed; 0 failed; 1 ignored` |
| `cargo test -p ocelli-wasm --lib -j 2` | copy | executed now | `151 passed; 0 failed; 2 ignored` |
| vitest over `stack-render.worker`, `stack-view`, `stack-workers`, `bulk` (Node 20) | copy | executed now | 4 files, `271 passed` |
| vitest `OcelliStackView.test.tsx` (Node 24, jsdom needs it) | copy | executed now | `13 passed` |
| M1 `stash_plane` without `plane.clear()` | copy | executed now | exactly `a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane` FAILED |
| M2 F-324 carry disabled | copy | executed now | 8 FAILED |
| M2b F-324 carry on the f32 arm only | copy | executed now | exactly the two `cache_frame_u16_keeps_*` FAILED |
| M3 `keep_voi_lut` without the `adopted_payload` filter | copy | executed now | the two `keep_voi_lut_refuses_*` FAILED |
| M4 mask accept without `is_resident` | copy | executed now | 3 FAILED |
| M4b `keep_voi_lut` without `is_resident` | copy | executed now | 4 FAILED |
| M5 charge `/ 2` | copy | executed now | cache 2 FAILED, session 25 FAILED |
| M6 `show_resident` without `stash_plane` | copy | executed now | 2 FAILED |
| M7 `remember_u16_frame` without `stash_plane` | copy | executed now | 2 FAILED |
| M8 `clear_selected_source` without `stash_plane` | copy | executed now | 6 FAILED |
| M11 cold u16 commit entry built from a copy of the words | copy | executed now | `151 passed; 0 failed`. Not caught. See S1 |
| M13 `compact_word` value compare | copy | executed now | 2 FAILED |
| M19 cold u16 commit materialises the plane | copy | executed now | 1 FAILED |
| M20 `cache_frame_u16` through `new_compact` of restored words | copy | executed now | all pass, which is expected because the result is the same entry |
| probe `p3_probe_f32_commit_holds_a_plane_outside_the_cached_entry` | copy, appended to `mod u16_wire` | executed now | `ok`, `plane Some((.., 262144))`, entry at another address, charge 1048576. See D1 |
| probe `p3_probe_u16_commit_shares_the_entry_handle` | copy | executed now | `ok` unmutated, `FAILED` under M11 |
| T1 to T7 TypeScript mutations | copy | executed now | each red as listed under Acceptance |
| batch numbers in README, `benchmarks.md`, AS_BUILT, allocation.json | `/data/projects/ocelli/.claude/scratch/F-322-progress.md` section "2026-12-16 13:46" | read now | every number matches |
| added-line tag census over `crates packages tools scripts` | index | executed now | 0 `F-322`, 0 `F-323`, 3 `F-324`, 114 `F-325`. The plan now says 109 was counted before the review |

## Defects

### D1, `docs/lld/cache.md` says a frame both displayed and cached costs no extra sample bytes outside the budget, and the f32 commit route holds a full plane outside it

**Where**: `docs/lld/cache.md:575-577`, "The `Lru` has no pin, so a frame both displayed and cached costs no extra sample bytes outside the budget." The code is `crates/ocelli-wasm/src/session.rs:924-933` (`cache_committed_frame`, f32 arm `self.stored_samples().to_vec()`) and `:1719-1737` (`remember_frame`).

**What**: `commit_cached_frame` (the f32 wire, which every signed CT frame and every frame with a non-exact sample takes) keeps the commit's own `Vec<Stored>` in `stored_samples`, 4 bytes per sample outside the budget, and builds the cache entry from a separate `to_vec()` copy. So a frame both displayed and cached through that route costs 4 bytes per sample outside the budget beside its in-budget entry. The sentence holds only for a resident show and the cold u16 commit, which share the handle. The base sentence it replaced said "8 bytes per sample outside the budget and 4 inside it", so the remediation replaced one number with a claim that is false for the common route.

**Why it is wrong**: a false sentence in an LLD is a defect under the microscope's claims rule. A reader sizing render-worker memory from it would undercount by one plane per view for signed CT.

**Evidence**: the probe commits 512 by 512 signed f32 samples through `commit_cached_frame`, then reads `stored_plane_buffer()` as `Some((.., 262144))` and finds the cache entry's handle at a different address, charged 1,048,576 bytes. That is 1 MiB inside the budget and another 1 MiB outside it.

**Scope and regression**: this is a doc defect only, and the code behaves as designed. Say that the resident show and the cold u16 commit share the entry's handle and add no sample bytes outside the budget, and that an f32 commit keeps its own plane, 4 bytes per sample, outside it. No test is needed.

## Smells

### S1, Nothing pins the cold u16 commit's shared handle that the plan and AS_BUILT claim

**Where**: `crates/ocelli-wasm/src/session.rs:928` (`Some(words) => CommittedFrame::new_u16(meta.columns, meta.rows, words)`). The claims are in `.claude/plans/F-325-design.md:519` ("The display and the entry share one handle") and `:541`, `docs/sprints/AS_BUILT.md` F-325 "a cold u16 commit shares one handle with its cache entry", and the doc comment at `session.rs:858-860`.

**What**: if the entry is built from `Rc::new((*words).clone())`, every in-crate test still passes (`151 passed; 0 failed`). The pixels stay right, but each cold commit then allocates and holds a second 2-byte-per-sample copy, and the display and the entry no longer share. That copy is exactly the memory the matched batch's RSS row credits to the promotion.

**Failure scenario**: a later refactor of `cache_committed_frame` (for example, building every entry through one constructor that takes owned words) silently doubles the cold u16 path's sample memory, and the three documents above stay as written.

**Evidence**: `p3_probe_u16_commit_shares_the_entry_handle` asserts `Rc::ptr_eq` between `session.displayed` and the entry's `samples_shared()`. It passes unmutated and fails under M11.

**Regression**: add that `Rc::ptr_eq` assertion to `the_cold_u16_commit_draws_every_f32_commit_byte` or as its own test.

### S2, A u16 commit's `last_frame` on a big-endian host answers the u16 words, while two doc comments say the path is correct there

**Where**: `crates/ocelli-wasm/src/session.rs:1778-1781` (`remember_u16_frame` copies the raw u16 wire into `last_frame` when `Stored::as_le_bytes` is `None`), against `:296-298` ("A u16 commit answers its words expanded to f32, four bytes per sample") and `:2761-2762` ("the path stays so the code is correct if one is added").

**What**: on a big-endian host `last_frame()` materialises the plane, gets `None` from `as_le_bytes`, and returns `self.last_frame`, which `remember_u16_frame` filled with the 2-byte u16 wire. So it returns `2n` bytes of u16 words where the doc promises `4n` bytes of f32. The resident show on the same host calls `mirror_wire_bytes`, which does expand to f32, so the two routes disagree.

**Failure scenario**: a big-endian target is added on the strength of the `:2761` sentence, and `last_frame` (and the video query built on it) returns half-length u16 bytes for every cold u16 commit. No test runs on a big-endian host.

**Evidence**: read from the code, and not executable here. `Stored::as_le_bytes` is `cfg!(target_endian = "little")` only (`crates/ocelli-core/src/value.rs:26-31`).

**Regression**: call `mirror_wire_bytes(&mut self.last_frame, self.displayed.as_ref())` in `remember_u16_frame`'s big-endian arm, as `show_resident` does. Or delete the big-endian mirror and the `:2761` sentence, as pass 2's N6 suggested.

## Nitpicks

### N1, `public-api.md` names the sink method after the export

`docs/lld/public-api.md:709-710` says "The bulk sink gains an optional `commit_cached_frame_u16` method". The `BulkSink` method is `commitAllocatedU16` (`packages/core/src/bulk.ts:109`). `commit_cached_frame_u16` is the `SessionBulkExports` member (`:162`) that `sessionBulkSink` calls. The same paragraph calls the field "optional ... on the section 24 frame message", while the render worker's frame message requires it. `typescript-packaging.md:217-218` words both correctly.

### N2, The plan's line citations drifted again

AC9 cites `session.rs:5274`, `:8076` and `:5433`, which are now `:5277`, `:8079` and `:5436`. AC26 cites `:1235` and `:185`, which are now `:1237` and `:187`. Every pointer is still within three lines of its target.

### N3, The plan's state table says `cache_frame_u16`'s entry takes "the caller's `Rc<Vec<u16>>`"

`.claude/plans/F-325-design.md:518`. `cache_frame_with_format` builds a fresh `Rc` from the bulk slot (`session.rs:668-669`), and no caller hands one in. Only the cold commit shares a caller-held handle.

## Verified clean

- All pass 2 nitpicks I rechecked: N3 (`last_frame` doc now says a u16 commit answers expanded f32), N4 (`stored_samples` doc and `cache.md` now distinguish the mono and colour routes), N7 (AS_BUILT now says the profile is recorded by the completion gate), and N2 (the plan now dates its 109 count). N5 (the redundant `invalidate_table` calls) and N6 (the big-endian mirror) stand as pass 2 left them. S2 above is a concrete consequence of N6.
- The plane state machine. Every assignment to `displayed` (`:713`, `:1393`, `:1721`, `:1776`) is paired with a stash or a take-and-clear, and `spare_plane` has no writer other than `stash_plane`, which clears first. So `take_stored_samples` sees a non-empty plane only when it is the current frame's.
- `show_resident` against the base. Only the sample adoption and the mirror changed. The mask restore, the VOI LUT show, `adopt_cpu_source(0)` and `adopted_payload` are unchanged.
- The charge is `sample_count * 4` plus mask and table for both forms (`image.rs:684-699`), which matches `cache.md:540-544` and the `stack.mjs:1482` and `:1731` bounds the doc comment cites.
- Shape rules: `wire_shape` computes both products in `u64` and narrows them checked. `u16_words` cannot fail after the shape check, so the `?` in `commit_current_frame` cannot leave a half-cleared commit.
- Bulk: `acceptTransferredFrame` checks the form and the odd length before `alloc`, and releases the ticket on any throw from `commitAllocatedU16`.
- Pool: lazy slots, the placeholder ports, `postRelease` on a null worker, and `terminate` through `worker?.`.
- Batch numbers in README, `benchmarks.md`, AS_BUILT and `allocation.json` match the record. The ledger rows for F-325 agree across BACKLOG, SPRINT_PLAN, CURRENT_SPRINT, SPRINT_TRACKER and `allocation.json`.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes (AC19), including `--memory` (AC23), the boundary suite (AC20), `cpu-canvas.mjs` (AC18), the oracle (AC21) and the size check (AC22). These are operator-host, browser or release-build evidence.
- The batch numbers were checked against the record, not re-measured.
- S2 is read from the code. No big-endian host was available.
- The React suite needed Node 24 (`~/.nvm/versions/node/v24.23.0`), because jsdom's dependency fails to load under the default Node 20.11. The other suites ran on Node 20.
- The copy and its probes were deleted after the pass. The target directory was left in place.

## REPORT

F-325 pass 3, session, cache and packaging. 1 defect, 2 smells, 3 nitpicks. Pass 2's S1 is fixed: the new RGB-draw test goes red exactly when `plane.clear()` is removed. Every F-323 and F-324 mutation proof still goes red, including a u16-only gating of the carry. D1: `cache.md` says a frame both displayed and cached costs no extra sample bytes outside the budget, and the f32 commit route holds a full plane outside it (probe: 262144-sample plane beside a separate 1 MiB entry). S1: nothing pins the cold u16 commit's shared handle that the plan and AS_BUILT claim, and copying the words leaves the whole suite green. S2: on a big-endian host a u16 commit's `last_frame` returns the u16 words, against two doc comments that promise f32 and correctness there.
