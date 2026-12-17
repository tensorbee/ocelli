# F-325 review, pass 2

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`, WIP commit `2326a56a` plus the staged edits. The index tree is `ddf0fc78b58dcd25ed121c21b513e9ef377bab2e`. No unstaged tracked path was reviewed. Every probe and mutation ran in the throwaway copy `/tmp/opencode/f325p2-session` with `CARGO_TARGET_DIR=/tmp/opencode/target-f325p2-session`, `-j 3`. The original tree was not modified.

**Author / reviewer**: The author is the F-325 implementer, the WIP commit and the staged edits. The reviewer is this independent agent pass, which did not author the staged tree. Independence is per changed material. The reviewer's probe tests are not part of the tree.

**Result**: 0 defects, 1 smell, 7 nitpicks.

## Acceptance challenged

- **AC9, the resident-show and u16 bit identity.** Independently derived cases: a resident show over a displaced displayed frame, and a cold u16 commit drawn through the compact handle. Mutations `MonoSource::get` Compact `+ 1.0`, `restore_into` U16 `word.wrapping_add(1)`, the charge `size_of::<Stored>() / 2`, and the removal of `self.displayed = Some(frame.samples_shared())` all turn the named tests red. A one-byte change to the fast path is caught by `resident_show_draws_the_same_bytes_as_the_restore` and `the_cold_u16_commit_draws_every_f32_commit_byte`. The new resident-show test at `crates/ocelli-wasm/src/session.rs:8076` fails under the `if self.displayed.is_none()` guard and passes unmutated.
- **AC9, the stale-plane clear.** A one-line mutation removing `plane.clear()` from `stash_plane` leaves the whole in-crate suite green (`150 passed; 0 failed; 2 ignored`), while a u16 commit after a materialised plane draws the previous frame's samples. The guard test covers the reader path only. See S1.
- **AC10, the compact charge.** The charge is `sample_count * size_of::<Stored>()` at `crates/ocelli-cache/src/image.rs:695-698`, and a u16 frame is charged 4 bytes per sample. A `/2` mutation fails 25 tests, including `u16_commit_builds_the_same_entry_and_draws_the_same_bytes` and `a_three_samples_per_pixel_u16_commit_matches_the_f32_route`.
- **AC13, the render worker u16 route.** A mutation that returns `"f32"` from `sampleFormatOf` fails four worker tests. A mutation that defaults an absent `sampleFormat` to `"f32"` fails exactly `refuses a frame with no sampleFormat rather than defaulting it to f32`.
- **AC15, the bulk absent form.** A mutation that refuses an absent handoff form fails 12 tests, including `defaults an absent handoff sampleFormat to f32`.
- **AC16, the React key memo.** The `same && false` mutation fails exactly `does not serialise the stack again on an index-only re-render`.
- **AC17, the pool start and warm.** Removing `warmStackDecoder(pool)` from `runShow` fails exactly `posts warm once to slot 0 on the first show, and nothing on a second show`. Forcing `eager` true fails three stack-worker tests.
- **AC22, the size ceilings.** `python3 scripts/pin_and_size_check.py --with-size` reports render `2,308,077` against `2,317,649`, decode `2,580,037` against `2,685,820`, and decode gzip `1,107,357` against `1,154,829`, all within budget, exit 0. The numbers match `docs/lld/build-targets.md:678-680`.
- **AC24, the batch.** The numbers in `docs/lld/benchmarks.md:712-723`, `README.md:157-159` and `docs/lld/feature-availability.md:35` match the 2026-12-16 section of `/data/projects/ocelli/.claude/scratch/F-322-progress.md`. The README and feature-availability rows now say the batch checks the opening frame and that the Rust and `cpu-canvas.mjs` tests prove byte identity.
- **AC25, no assertion value changed.** Four F-323/F-324 assertions read the entry through `restore_into` instead of `entry.samples()`, with the expected values unchanged. A one-word U16 mutation fails all four, so the edit is meaning-preserving.
- **AC27, the tag census.** Over added lines of `git diff --cached 5b0ca350 -- crates packages tools scripts`: 0 `F-322`, 0 `F-323`, 3 `F-324`, 114 `F-325`. The plan's census at `.claude/plans/F-325-design.md:1469-1471` still says 109 `F-325`. See N2.
- **AC29, onepost out.** The plan and `docs/lld/benchmarks.md:726-729` record `final-b` within noise and `final-a` taken. `docs/hld/21-worker-protocol.md` is unchanged.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache --lib -j 3` | staged tree copy | executed now | `44 passed; 0 failed; 1 ignored` |
| `cargo test -p ocelli-wasm --lib -j 3` | copy | executed now | `150 passed; 0 failed; 2 ignored` |
| `cargo test -p ocelli-wasm --lib -j 3 -- session::tests` | copy | executed now | `115 passed; 0 failed; 2 ignored; 35 filtered` |
| `node_modules/.bin/vitest run` over the five in-area suites | copy | executed now | `5 passed`, `284 passed` |
| mutation `cpu.rs` `MonoSource::get` Compact `+ 1.0` | copy | executed now | 3 FAILED, including `resident_show_draws_the_same_bytes_as_the_restore` and `the_cold_u16_commit_draws_every_f32_commit_byte` |
| mutation `image.rs` `restore_into` U16 `word.wrapping_add(1)` | copy | executed now | 14 FAILED, including the four edited F-323/F-324 tests |
| mutation `image.rs` `bytes()` `size_of::<Stored>() / 2` | copy | executed now | 25 FAILED, including `u16_commit_builds_the_same_entry_and_draws_the_same_bytes` (panic at `session.rs:9630`) and `a_three_samples_per_pixel_u16_commit_matches_the_f32_route` |
| mutation `session.rs` `remember_u16_frame` without `stash_plane` | copy | executed now | exactly `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` FAILED |
| mutation `session.rs` without the F-324 `peek` carry | copy | executed now | 8 FAILED, including both `cache_frame_u16_keeps_the_resident_frames_*` tests |
| mutation `session.rs` `keep_voi_lut` without the `adopted_payload` filter | copy | executed now | exactly the two `keep_voi_lut_refuses_*` tests FAILED |
| mutation `session.rs` without `self.displayed = Some(frame.samples_shared())` | copy | executed now | many FAILED, including the three resident-show tests |
| mutation `session.rs` `if self.displayed.is_none()` guard | copy | executed now | exactly `a_resident_show_over_a_displaced_displayed_frame_draws_the_new_contents_samples` FAILED |
| mutation `session.rs` `show_resident` without `stash_plane` | copy | executed now | 2 FAILED: `a_colour_cine_reuses_one_plane_across_shows_and_draws`, `a_stack_change_keeps_the_cache_and_the_epoch_gates_it` |
| mutation `session.rs` `stash_plane` without `plane.clear()` | copy | executed now | `150 passed; 0 failed; 2 ignored` in the full lib, `115 passed` in `session::tests`. Not caught. See S1 |
| probe: f32 commit, RGB draw to materialise, u16 commit, RGB draw | copy | executed now | unmutated `ok`; with `plane.clear()` removed `FAILED`, `stale plane answered the draw`, `left: [10, 20, 30, 255, 40, 50, 60, 255]`, `right: [200, 210, 220, 255, 230, 240, 250, 255]` |
| mutation `stack-render.worker.ts` `sampleFormatOf` returns `"f32"` | copy | executed now | 4 worker tests FAILED |
| mutation `stack-render.worker.ts` absent defaults to `"f32"` | copy | executed now | exactly `refuses a frame with no sampleFormat rather than defaulting it to f32` FAILED |
| mutation `stack-workers.ts` `if (eager \|\| index === 0)` to `if (true)` | copy | executed now | 3 stack-worker tests FAILED |
| mutation `stack-view.ts` remove `warmStackDecoder(pool)` | copy | executed now | exactly `posts warm once to slot 0 on the first show, and nothing on a second show` FAILED |
| mutation `bulk.ts` absent form refused | copy | executed now | 12 FAILED, including `defaults an absent handoff sampleFormat to f32` |
| mutation `OcelliStackView.tsx` `same && false` | copy | executed now | exactly `does not serialise the stack again on an index-only re-render` FAILED |
| `python3 scripts/pin_and_size_check.py --with-size` | copy | executed now | exit 0, render 2,308,077, decode 2,580,037, gzip 1,107,357, video 3,166,388, mpeg2 3,258,297, volume 3,561,298, all within budget |
| `python3 scripts/prose_check.py --staged` | index | executed now | `OK: voice rules clean over 20 file(s)` |
| `python3 scripts/prose_check.py` | worktree | executed now | `OK: voice rules clean over 2506 file(s)` |
| `git ls-files -s tools/bench/node_modules` | index | executed now | no output, so the path is untracked. `git status --short` shows `?? tools/bench/node_modules` |
| tag census over `git diff --cached 5b0ca350 -- crates packages tools scripts` | index | executed now | 0 `F-322`, 0 `F-323`, 3 `F-324`, 114 `F-325` |
| `git write-tree` | index | executed now | `ddf0fc78b58dcd25ed121c21b513e9ef377bab2e` |
| ledger lookup for the staged tree | `/data/projects/ocelli/.claude/verify-ledger.json` | executed now | four entries, none matching `ddf0fc78`. The worktree has no `.claude/verify-ledger.json` |

## Defects

None.

## Smells

### S1, The `stash_plane` clear is load-bearing and no test goes red when it is removed

**Where**: `crates/ocelli-wasm/src/session.rs:2803-2811`, especially `plane.clear()` at `:2807`. The call sites are `show_resident` at `:1392`, `remember_u16_frame` at `:1775` and `clear_selected_source` at `:710`. The guard test is `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` at `:10241-10266`.

**What**: `stash_plane` moves a materialised plane into `spare_plane` and clears it first. The clear is what stops a later `take_stored_samples` at `:2589` from answering a u16 displayed frame's RGB or Converted draw with the previous frame's samples. Removing the clear leaves the plane with its old length and contents, so `take_plane` returns it, `take_stored_samples` sees a non-empty plane and does not restore from the displayed handle.

**Why it is wrong**: The clear is a plausible future edit (for example, a refactor that moves the clear to the caller), and the in-crate suite stays green: `cargo test -p ocelli-wasm --lib` reports `150 passed; 0 failed; 2 ignored`. The guard test exercises only the `stored_samples()` reader path at `:2337`, which uses `get_or_init` and ignores the spare. The draw path, `take_stored_samples`, is not covered.

**Evidence**: A probe appended to the copy's `session.rs` in the `session_cache` module: commit f32 A, draw RGB to materialise A's plane, commit u16 B through `commit_cached_frame_u16`, draw RGB. Unmutated: `ok`. With `plane.clear()` removed: `FAILED`, `stale plane answered the draw`, `left: [10, 20, 30, 255, 40, 50, 60, 255]`, `right: [200, 210, 220, 255, 230, 240, 250, 255]`. The copy was restored from `/tmp/opencode/clean-session.rs`, and the full lib then reported `150 passed; 0 failed; 2 ignored`.

**Scope and regression**: A later edit that drops the clear would draw the previous frame's samples for a u16 frame through the RGB or Converted route, with no test failure. Add the probe as a test, or extend `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` to draw through `draw_committed_rgb` after the u16 commit. The plan's AC9 names `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` as the stale-plane guard, so the AC's evidence is weaker than its claim.

## Nitpicks

### N1, The plan's line citations drifted after the pass-1 additions

`.claude/plans/F-325-design.md` cites `session.rs:3088` for the `commit_cached_frame_u16` export, which is now at `:3092`, `:3173` for `cache_frame_u16`, now `:3177`, `:1355` for `show_resident`, now `:1357`, `:1233` for `keep_voi_lut`, now `:1235`, and `:9825` and `:9858` for the two `cache_frame_u16_keeps_the_resident_frames_*` tests, now `:9860` and `:9893`. The drift is from the pass-1 remediation, which added lines. The pointers still resolve near the named code, so this is cosmetic.

### N2, AC27's census says 109 `F-325`, the staged tree has 114

`.claude/plans/F-325-design.md:1469-1471` says the census over `git diff 5b0ca350` moves to 0 `F-322`, 0 `F-323`, 3 `F-324` and 109 `F-325`. The current staged tree has 114 `F-325`, because the pass-1 remediation added five `F-325`-tagged test comments. The AC still holds: every added tag names F-325 or the real F-324 carry. Update the count or say the census was taken before the remediation.

### N3, `last_frame` says "bytes accepted by the last successful commit", a u16 commit answers the expanded f32 bytes

`crates/ocelli-wasm/src/session.rs:298` says "Bytes accepted by the last successful commit". For a u16 commit, `remember_u16_frame` at `:1776` clears `last_frame`, and `last_frame` at `:306` materialises the u16 handle into a `Stored` plane and returns its little-endian f32 bytes. So the answer is 4 bytes per sample, not the accepted 2. The doc at `:300-304` says the resident show materialises, but not that a u16 commit's `last_frame` is the expanded form. Say "the displayed samples as little-endian f32 bytes".

### N4, `stored_samples` and cache.md say the draw reads the handle directly, the u16 RGB and Converted routes materialise

`crates/ocelli-wasm/src/session.rs:2330-2332` says "The draw does not call this: it reads the handle directly." `docs/lld/cache.md:574` says "the CPU raster reads that handle directly". Both are true for the monochrome route at `:2528-2534`, which uses `MonoSource::Compact` or `MonoSource::Stored`. They are not true for the RGB route at `:2560` and the Converted route at `:2577`, which call `take_stored_samples` and materialise a u16 handle. Say "the monochrome route reads that handle directly, the colour routes materialise a u16 handle once".

### N5, Three new `invalidate_table` calls are self-documented as redundant

`crates/ocelli-wasm/src/session.rs:1221-1223`, `:1304-1306` and `:1893-1895` each add an `invalidate_table()` call with a comment saying the descriptor's fresh identity would clear the table through `prepare_table` anyway. Each call also bumps the table generation twice, once here and once in `prepare_table`. The `cpu.rs:2039-2052` doc already calls this a belt-and-braces hook, so the pattern is deliberate. A reader still has to check whether the calls are load-bearing. They are not, per their own comments.

### N6, The big-endian mirror is still unreachable and untested

Pass 1's N4 asked to keep the big-endian mirror only if a big-endian target is real and to name that target. The path remains at `crates/ocelli-wasm/src/session.rs:1397-1399`, `:1777-1779` and `:2765-2788`, and `:2761` now says "No supported target is big-endian today, and the path stays so the code is correct if one is added." That is an honest resolution, but the code is still unreachable on every supported target and no test executes it. If no big-endian target is planned, deleting it would remove a case a reader must consider.

### N7, AS_BUILT's "Verification" sentence and the sprint tracker's "not measured" disagree

`docs/sprints/AS_BUILT.md:9647-9648` says "The feature profile on the final staged tree, the ten stack modes, the boundary suite and `cpu-canvas.mjs`." `docs/sprints/SPRINT_TRACKER.md:322` says `not measured`, and this clone has no ledger entry for the staged tree `ddf0fc78`. The ledger is per-clone and gitignored, so the receipt may be recorded after this review. As written, the sentence reads as a passed gate, while the tracker reads as pending. Say "the feature profile is recorded by the completion gate" or update the tracker when the gate is recorded.

## Verified clean

- **Pass-1 D1** (absent `sampleFormat` refused): `packages/core/src/stack-render.worker.ts:678-681` refuses absent, `packages/core/src/bulk.ts:685` defaults absent to `"f32"`, `docs/lld/public-api.md:705` and `docs/lld/typescript-packaging.md:221-223` say the render worker refuses and `bulk.ts` alone defaults. The worker test at `packages/core/src/stack-render.worker.test.ts:1090` and the bulk test at `packages/core/src/bulk.test.ts:1771` pin both behaviours.
- **Pass-1 D2** (AC17 eager count): `.claude/plans/F-325-design.md:584` now says "starts every slot eagerly when a factory or an explicit count is given" and names `warms the stock factory's slot 0 once for an explicit count` at `packages/core/src/stack-workers.test.ts:146`.
- **Pass-1 D3** (AS_BUILT mutation proofs): `docs/sprints/AS_BUILT.md:9640-9642` now says "Mutation proofs are recorded in the plan's per-area records and in the tests named beside each change", which matches the plan.
- **Pass-1 D4** (`tools/bench/node_modules`): `git ls-files -s tools/bench/node_modules` returns nothing, `.gitignore:74` covers it, and `git status --short` shows it as `??`.
- **Pass-1 S1** (resident show over a displaced displayed frame): the new test `a_resident_show_over_a_displaced_displayed_frame_draws_the_new_contents_samples` at `crates/ocelli-wasm/src/session.rs:8076` passes unmutated and fails exactly under the `if self.displayed.is_none()` guard.
- **Pass-1 S2** (first-show warm wiring): the new test `posts warm once to slot 0 on the first show, and nothing on a second show` at `packages/core/src/stack-view.test.ts:835` passes and fails exactly when `warmStackDecoder(pool)` is removed from `packages/core/src/stack-view.ts:1003`.
- **Pass-1 S3** (absent-form seam): the worker test at `packages/core/src/stack-render.worker.test.ts:1090` and the bulk test at `packages/core/src/bulk.test.ts:1771` pin the two sides.
- **Pass-1 S4** ("drawn bytes identical"): `README.md:157-159` and `docs/lld/feature-availability.md:35` now say the batch checks the opening frame and that the Rust and `cpu-canvas.mjs` tests prove byte identity.
- **Pass-1 N1**: `Cargo.toml:246-249` no longer says "Experiment:".
- **Pass-1 N2**: `docs/lld/benchmarks.md:702-705` says the three Ocelli trees were startup, `final-a` and `final-b`, with the legacy trial as the reference.
- **Pass-1 N3**: `docs/lld/benchmarks.md:728-731` says the failure rows go to `--out`, which the batch points at an ignored directory.
- **Pass-1 N5**: `crates/ocelli-wasm/src/session.rs:181-186` now says the draw's materialization reuses the spare and a shared-borrow reader allocates beside it.
- **Pass-1 N6**: `.claude/plans/F-325-design.md:592` now names the four `restore_into` edits and says the expected values are unchanged.
- **Cache**: `cargo test -p ocelli-cache --lib` 44 passed, 1 ignored. The compact charge at `crates/ocelli-cache/src/image.rs:695-698` is `sample_count * 4`, and the `/2` mutation fails 25 tests.
- **Session**: `cargo test -p ocelli-wasm --lib` 150 passed, 2 ignored. The u16 commit, the resident show, the F-323 refusal, the F-324 carry and the lazy-start condition all fail under the mutations in the Evidence table.
- **Worker and pool**: the u16 route, the absent refusal, the lazy start and the first-show warm all pass, and each fails under its named mutation.
- **Bulk**: the u16 route, the missing-export refusal, the odd-length refusal, the foreign-form refusal and the absent default pass.
- **React**: the key memo passes. The `same && false` mutation fails one test.
- **Packaging**: `python3 scripts/pin_and_size_check.py --with-size` exit 0, all ceilings met, the numbers match `docs/lld/build-targets.md:678-680`.
- **Prose**: `python3 scripts/prose_check.py --staged` clean over 20 files, the full run clean over 2506 files.
- **`releaseBodies` and lazy slots**: `postRelease` resolves `false` for a slot whose `worker` is `null` at `packages/core/src/stack-workers.ts:816-819`, so `releaseBodies` at `:460-465` counts only workers that held a body. A lazy slot never held one, and `postStackFetch` starts a worker before posting at `:734-756`, so a fetch in flight always has a worker. Clean.
- **`connectStackRenderWorker` placeholders**: an inactive slot gets a placeholder port at `packages/core/src/stack-workers.ts:652-658`, and activation replaces it with a real channel at `:743-749`. The render worker's `onConnect` closes the dead port at `packages/core/src/stack-render.worker.ts:1211-1217`. Clean.
- **The four edited F-323/F-324 tests** still bite: a one-word U16 mutation fails all four, so the `restore_into` edit is meaning-preserving.
- **`keep_voi_lut`** is unchanged from `5b0ca350`, so F-323's guard is intact.
- **`expectedWireBytes` halving** is safe because `readFrameFactsRecord` enforces `sampleLen` as `pixels * (4 | 12)`.

## Limitations and handoff

- AC18's `cpu-canvas.mjs` counts were read from the docs and the code, not executed. AC19 (ten stack modes), AC20 (boundary suite), AC21 (oracle) and AC23 (memory bounds) were not run. They are operator-host or GPU/browser evidence.
- AC24's numbers were verified against the recorded batch section, not re-measured. The review cannot establish the host, browser or load threshold.
- The size check read the existing `pkg` artefacts in the copy. `crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm` is dated 2026-12-16T16:30, while `session.rs` is dated 2026-12-16T18:24, so the artefacts may predate the last source edits. A release rebuild is the only meaningful measurement, and this pass did not run one.
- The verification receipt behind `docs/sprints/AS_BUILT.md`'s "Verification" line was not inspected, because `bin/ocelli.sh gate` was out of scope for this pass. The ledger has no entry for `ddf0fc78`.
- The review tree is the index at `5b0ca350` plus the staged edits. Any remediation changes the tree and needs a fresh pass.
- The reviewer ran every mutation in `/tmp/opencode/f325p2-session` and deleted the copy, the target directory and the backups after the pass. The original tree was not modified.
- The author's identity cannot be established from a generated trailer alone. This pass is an independent review of the staged material, not a self-review.

## REPORT

F-325 pass 2, session, cache and packaging. 0 defects, 1 smell, 7 nitpicks. All four pass-1 defects and all four pass-1 smells are fixed, and every new test named by pass 1 goes red under the mutation pass 1 named. The one smell is a coverage gap: the `plane.clear()` in `stash_plane` is load-bearing, and removing it leaves the whole in-crate suite green while a u16 commit after a materialised plane draws the previous frame's samples through the RGB route. The bit-identity, charge, F-323 and F-324 guarantees are intact under one-byte mutations. The size numbers and the batch numbers match their records. The tag census matches the tree but not the plan's stale 109 count. The review is bounded: the stack modes, the boundary suite, the oracle, the memory run and the completion gate were not executed.
