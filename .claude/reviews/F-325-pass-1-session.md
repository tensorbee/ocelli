# F-325 review, pass 1

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`, WIP commit `2326a56a` plus the staged edits. The index was the review tree. No unstaged tracked path was reviewed. Every probe and mutation ran in the throwaway copy `/tmp/opencode/f325-session` with `CARGO_TARGET_DIR=/tmp/opencode/target-f325-session`. The original tree was not modified.

**Author / reviewer**: The author is the F-325 implementer, the WIP commit and the staged edits. The reviewer is this independent agent pass, which did not author the staged tree. Independence is per changed material. The reviewer's probe tests are not part of the tree.

**Result**: 4 defects, 4 smells, 6 nitpicks.

## Acceptance challenged

- **AC17, "skips custom factories and eager counts".** Independently derived case: `openStackDecodePool({}, { modules, decodeWorkers: 2 })` then `warmStackDecoder(pool)`. The stock factory is absent, so `warm: factory === undefined` is true and slot 0 receives `start` then `warm`. The AC says eager counts are skipped. Observed `PROBE slot 0 ["start","warm"]` and `PROBE slot 1 ["start"]`. The existing test at `packages/core/src/stack-workers.test.ts:112` covers only a custom factory. See D2.
- **The compatibility claim, "an absent `sampleFormat` is `f32`, so an older decode worker still works with a newer render worker".** Independently derived case: a frame message without `sampleFormat` into `commitFrame`. Observed `{"kind":"presented","id":1,"ok":false,"index":0,"epoch":1,"code":"attribute"}`. The render worker refuses absent at `packages/core/src/stack-render.worker.ts:678-681` and requires the key at `:739`. See D1.
- **AC8 and AC9, the u16 and resident bit identity.** Mutations of the compact read (`MonoSource::get` `+1.0`), the u16 restore (`word.wrapping_add(1)`), the charge (`size_of::<Stored>() / 2`), the stale-plane stash, the F-324 carry and the F-323 filter all turned the named tests red. The resident-show "other frame" case is not covered by an existing test. See S1.
- **AC10, the compact charge.** The charge is `sample_count * 4` at `crates/ocelli-cache/src/image.rs:684-699`, and a u16 frame is charged the same 4 bytes per sample as `docs/lld/cache.md:539-543` says. A `/2` mutation fails `u16_commit_builds_the_same_entry_and_draws_the_same_bytes` and `a_three_samples_per_pixel_u16_commit_matches_the_f32_route`.
- **AC13, the render worker u16 route.** A mutation that returns `"f32"` from `sampleFormatOf` fails four worker tests.
- **AC16, the React key memo.** A mutation that disables the same-signature short circuit (`same && false`) fails `does not serialise the stack again on an index-only re-render`. A mutation that always serialises the cached key fails six tests.
- **AC22, the size ceilings.** `python3 scripts/pin_and_size_check.py --with-size` reports render 2,308,077 against 2,317,649, decode 2,580,037 against 2,685,820 and gzip 1,107,357 against 1,154,829. The numbers match `docs/lld/build-targets.md:677-680`.
- **AC24, the batch.** The numbers in `docs/lld/benchmarks.md:712-723`, `README.md:157-159` and `docs/lld/feature-availability.md:35` match the 2026-12-16 section of `/data/projects/ocelli/.claude/scratch/F-322-progress.md`. The "drawn bytes identical" sentence is not asserted by the trial. See S4.
- **AC25, "no existing assertion is changed".** Four F-323/F-324 assertions were rewritten from `entry.samples()` to `restore_into` at `crates/ocelli-wasm/src/session.rs:7471-7473`, `:7521-7523`, `:7570-7572` and `:8125-8127`. The expected values are unchanged and the tests still fail under a one-word mutation. See N6.
- **AC27, the tag census.** Over added lines of `git diff --cached 5b0ca350 -- crates packages tools scripts`: 0 `F-322`, 0 `F-323`, 3 `F-324`, 109 `F-325`. The plan's census at `.claude/plans/F-325-design.md:1458-1463` matches.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache --lib` | staged tree copy | executed now | 44 passed, 1 ignored |
| `cargo test -p ocelli-wasm --lib -j 3 -- session::tests` (in-area) | copy | executed now | 16 passed, 1 ignored (`resident_show_timing`) |
| mutation `cpu.rs` `MonoSource::get` Compact arm `+ 1.0` | copy | executed now | `resident_show_draws_the_same_bytes_as_the_restore` and `the_cold_u16_commit_draws_every_f32_commit_byte` FAILED |
| mutation `image.rs` `restore_into` U16 `word.wrapping_add(1)` | copy | executed now | `the_cold_u16_commit_draws_every_f32_commit_byte`, `the_cold_u16_commit_answers_the_same_stored_samples_and_last_frame` and `u16_roundtrip_all_values` FAILED, 5 compact tests passed |
| mutation `image.rs` `bytes()` `size_of::<Stored>() / 2` | copy | executed now | `u16_commit_builds_the_same_entry_and_draws_the_same_bytes` and `a_three_samples_per_pixel_u16_commit_matches_the_f32_route` FAILED |
| mutation `session.rs` `remember_u16_frame` without `stash_plane` | copy | executed now | `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` FAILED |
| mutation `session.rs` without the F-324 `peek` carry | copy | executed now | `cache_frame_u16_keeps_the_resident_frames_mask_on_a_same_content_recache` and `..._voi_lut_on_a_same_content_recache` FAILED |
| mutation `session.rs` `keep_voi_lut` without the `adopted_payload` filter | copy | executed now | `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` and `..._whose_index_is_not_the_displayed_one` FAILED |
| mutation `session.rs` `show_resident` without `self.displayed = Some(frame.samples_shared())` | copy | executed now | `a_shown_frame_owns_its_samples_across_cache_changes` and `resident_show_draws_the_same_bytes_as_the_restore` FAILED |
| mutation `session.rs` `show_resident` with `if self.displayed.is_none()` guard | copy | executed now | existing resident tests pass, probe `probe_resident_show_over_a_displaced_displayed_frame` FAILED, the unmutated probe passes |
| mutation `image.rs` U16 `+1` against the four edited F-323/F-324 tests | copy | executed now | all four FAILED |
| mutation `stack-render.worker.ts` `sampleFormatOf` returns `"f32"` | copy | executed now | 4 worker tests FAILED, 38 passed |
| mutation `OcelliStackView.tsx` `same && false` | copy | executed now | `does not serialise the stack again on an index-only re-render` FAILED, 12 passed |
| mutation `OcelliStackView.tsx` `same` returns `JSON.stringify(cached.key)` | copy | executed now | 6 tests FAILED, 7 passed |
| probe `openStackDecodePool({}, { modules, decodeWorkers: 2 })` then `warmStackDecoder` | copy | executed now | `PROBE slot 0 ["start","warm"]`, `PROBE slot 1 ["start"]` |
| probe absent `sampleFormat` frame | copy | executed now | `{"kind":"presented","id":1,"ok":false,"index":0,"epoch":1,"code":"attribute"}` |
| `node_modules/.bin/vitest run packages/core/src/stack-render.worker.test.ts packages/core/src/stack-workers.test.ts packages/react/src/OcelliStackView.test.tsx packages/core/src/bulk.test.ts packages/core/src/stack-view.test.ts` | copy | executed now | 5 files, 278 passed |
| `python3 scripts/pin_and_size_check.py --with-size` | copy | executed now | render 2,308,077, decode 2,580,037, gzip 1,107,357, all within budget, `OK: wasm-bindgen, wgpu pinned exactly, wasm size within budget, package licences match` |
| `git ls-files -s tools/bench/node_modules` | original tree index | executed now | `120000 65e8baeb3f13492fe0566db18a51dd2924d3704f 0 tools/bench/node_modules`, `readlink` returns `/data/projects/ocelli/tools/bench/node_modules` |
| tag census over `git diff --cached 5b0ca350 -- crates packages tools scripts` | index | executed now | 0 `F-322`, 0 `F-323`, 3 `F-324`, 109 `F-325` |

## Defects

### D1, An absent `sampleFormat` is refused, not defaulted to `f32`

**Where**: `packages/core/src/stack-render.worker.ts:678-681` and `:739`, against `.claude/plans/F-325-design.md:446-447`, `docs/lld/public-api.md:703-704` and `docs/lld/typescript-packaging.md:220-221`.

**What**: The render worker requires `sampleFormat` in `exactKeys`, and `sampleFormatOf` throws `FrameRefused("attribute")` for `undefined`. The plan and both docs say an absent field is `"f32"` so an older decode worker still works with a newer render worker.

**Why it is wrong**: The compatibility claim is false. A pre-F-325 decode worker posts no `sampleFormat`, and the newer render worker refuses every frame it sends. `packages/core/src/bulk.ts:680-681` does default absent to `f32`, but that is the session-side handoff path, not the render worker's frame path.

**Evidence**: Probe appended to the copy's `packages/core/src/stack-render.worker.test.ts`, run with `node_modules/.bin/vitest run packages/core/src/stack-render.worker.test.ts`. The reply was `{"kind":"presented","id":1,"ok":false,"index":0,"epoch":1,"code":"attribute"}`. The test file was restored from `/tmp/opencode/worker.test.ts.bak`.

**Scope and regression**: Affects any caller that mixes an older `@ocelli/core` decode worker with a newer render worker, the exact compatibility the plan promises. The smallest regression is one frame message with no `sampleFormat`, refused with `attribute`. Fix the prose or make the render worker default absent to `f32`, and add a test for the chosen behaviour.

### D2, AC17 says eager counts are skipped, the pool warms slot 0 for an explicit `decodeWorkers`

**Where**: `.claude/plans/F-325-design.md:579` against `packages/core/src/stack-workers.ts:427` and `:431`.

**What**: `warm: factory === undefined` is true when the caller supplies an explicit `decodeWorkers` count and no factory, so `warmStackDecoder` posts `warm` to slot 0. AC17 says the pool "skips custom factories and eager counts".

**Why it is wrong**: The acceptance criterion is not met. The stock factory plus an explicit count is an "eager count" in AC17's language, and it is warmed.

**Evidence**: Probe in the copy's `packages/core/src/stack-workers.test.ts`, run with `node_modules/.bin/vitest run packages/core/src/stack-workers.test.ts -t probe --silent=false --reporter=verbose`. Output: `PROBE eager pool size 2 workers 2`, `PROBE slot 0 ["start","warm"]`, `PROBE slot 1 ["start"]`. The test file was restored from `/tmp/opencode/sw.test.ts.bak`.

**Scope and regression**: The behaviour is benign, because the eager slots are started anyway, but the AC and the implementation disagree, and no test covers an explicit count without a factory. Fix the AC wording or gate `warm` on `options.decodeWorkers === undefined`, and add the missing test.

### D3, AS_BUILT says mutation proofs are recorded in the experiment commits, the plan says most record none

**Where**: `docs/sprints/AS_BUILT.md:9640-9641` against `.claude/plans/F-325-design.md:668-670`, `:715`, `:754`, `:808`, `:869`, `:932`, `:979` and `:1013`.

**What**: The F-325 entry says "Mutation proofs are recorded in the experiment commits and the plan." The plan's Area A, D, F and I records say those commit messages print a subject and an empty body, so no mutation proof is recorded.

**Why it is wrong**: The AS_BUILT claim is false. The plan itself is the counter-evidence.

**Evidence**: `grep -n "no mutation proof\|record no mutation\|mutation proof" .claude/plans/F-325-design.md` returns the lines above. `git log -1 --format=%B` on the named experiment commits prints a subject and no body.

**Scope and regression**: This is a completion claim in the delivery record. A reader trusting it will look for mutation proofs in commits that have none. Correct the sentence to name the tests and the plan's per-area records, or delete it.

### D4, `tools/bench/node_modules` is a staged absolute-path symlink

**Where**: `tools/bench/node_modules` in the staged tree.

**What**: The index records mode `120000` with blob `65e8baeb3f13492fe0566db18a51dd2924d3704f`, and `readlink tools/bench/node_modules` returns `/data/projects/ocelli/tools/bench/node_modules`. That is an absolute host path committed into the tree.

**Why it is wrong**: A tracked build artefact with an absolute path is not portable, breaks a fresh clone and CI, leaks the developer's directory layout, and shadows the real `node_modules`. It is also an ignored artefact that the content gate would not see if it were not staged.

**Evidence**: `git ls-files -s tools/bench/node_modules` and `readlink tools/bench/node_modules`.

**Scope and regression**: Affects every checkout of the tree and the `tools/bench` install. Remove the entry from the index and the tree, and add `tools/bench/node_modules` to the ignore rules if it is not already there.

## Smells

### S1, No test proves a resident show over an already-displayed frame of other content

**Where**: `crates/ocelli-wasm/src/session.rs:1389` and `crates/ocelli-wasm/src/session.rs:8038-8064`.

**What**: `show_resident` unconditionally replaces `self.displayed` with the shown entry's handle. A guard mutation `if self.displayed.is_none()` survives every existing resident test, because `clear_selected_source` clears `displayed` on a scroll and the tests show after a scroll. The reachable case is a cache-only re-commit that displaces the displayed entry under the same key, then a resident show of the new content.

**Why it is wrong**: The "resident show draws another frame's samples" defect class is only covered for the cleared-display path. The guard mutation is a plausible future edit that would draw the wrong frame's samples.

**Evidence**: Probe `probe_resident_show_over_a_displaced_displayed_frame` in the copy. Unmutated: `ok`. With the `is_none()` guard: `FAILED`, `the resident show reused the previously displayed frame's samples`.

**Scope and regression**: A later edit that guards the assignment would silently draw the previously displayed frame. Add the probe as a test, or extend `cache_frame_displaces_a_resident_entry_of_other_content` to call `show_resident` and assert the drawn bytes.

### S2, The first-show warm wiring in `createStackView` is untested

**Where**: `packages/core/src/stack-view.ts:1003`.

**What**: `runShow` calls `warmStackDecoder(pool)`, but no test in `packages/core/src/stack-view.test.ts` mentions `warm`. The only warm test calls `warmStackDecoder` directly at `packages/core/src/stack-workers.test.ts:112`.

**Why it is wrong**: AC17 says the pool "warms it once on the first show". The wiring that makes the first show warm is not executed by any test, so a change that drops the call would not go red.

**Evidence**: `grep -rn "warm" packages/core/src/stack-view.test.ts packages/react/src/OcelliStackView.test.tsx` returns nothing.

**Scope and regression**: A later edit that removes the call would leave the WASM instance cold on the first show, and the suite would stay green. Add a view-level test that asserts a `warm` message on the first show.

### S3, The `bulk.ts` absent-form default and the render worker's absent refusal are untested

**Where**: `packages/core/src/bulk.ts:680-681`, `packages/core/src/bulk.test.ts:1526-1700` and `packages/core/src/stack-render.worker.test.ts`.

**What**: `bulk.ts` defaults an absent `sampleFormat` to `f32`. The new bulk group tests `f32`, `u16` and a foreign form, but not absent. The render worker refuses absent, and no test asserts that either.

**Why it is wrong**: The two sides disagree, and neither behaviour is pinned by a test. A change to either default would be silent.

**Evidence**: The new bulk group's cases at `packages/core/src/bulk.test.ts:1591-1700`. The worker tests set `sampleFormat` in every frame builder at `packages/core/src/stack-render.worker.test.ts:352`.

**Scope and regression**: The absent case is the compatibility seam. Add one test per side for the chosen behaviour.

### S4, "with the drawn bytes identical" overstates what the batch asserts

**Where**: `README.md:159` and `docs/lld/feature-availability.md:35`, against `tools/bench/src/stack_trial.mjs:397`, `:544` and `:563`.

**What**: The README and the feature-availability row attribute "the drawn bytes identical" to the 2026-12-16 matched batch. The trial's `--baseline` check compares only `row.opening` RGBA at `:563`, the `legacyDifference` is computed at `:544` but never asserted, and `bytes` is only captured at DPR 1 at `:397`. The Rust tests prove byte identity for the new paths, but the batch does not.

**Why it is wrong**: The sentence reads as if the batch proved every drawn frame identical. It proved the opening frame at DPR 1 and computed a difference it does not assert.

**Evidence**: `grep -n "legacyDifference" tools/bench/src/stack_trial.mjs` returns only the assignment at `:544`. The `--baseline` assertion is `row.opening` only.

**Scope and regression**: A reader will treat the batch as the byte-identity evidence. Point the sentence at the Rust tests, or assert the difference in the trial.

## Nitpicks

### N1, `Cargo.toml` still labels the promoted profile "Experiment:"

`Cargo.toml:247`. The per-package profile is promoted, but the comment still says "Experiment: per-package optimisation level". Relabel it or drop the word.

### N2, The benchmarks section says "three trees" and lists legacy instead of `final-b`

`docs/lld/benchmarks.md:702-703`. The batch record is `cpu10 final-a, cpu11 final-b, cpu12 startup`. The section lists startup, `final-a` and the legacy trial as the three trees, then discusses `final-b` separately. Say the three Ocelli trees were startup, `final-a` and `final-b`, with the legacy trial as the reference.

### N3, The failure rows are written to `--out`, not a guaranteed ignored directory

`docs/lld/benchmarks.md:728` says "in an ignored directory". `tools/bench/src/stack_trial.mjs:478` sets `failureDir = values.out`, so an operator who passes a tracked `--out` writes failure rows into the tree. The batch used an ignored directory, but the code does not enforce it.

### N4, The big-endian mirror path is unreachable on every supported target and has no test

`crates/ocelli-wasm/src/session.rs:1392` and `:1767-1770` gate `mirror_wire_bytes` on `Stored::as_le_bytes(&[]).is_none()`. `crates/ocelli-core/src/value.rs:30-36` makes that a compile-time false on little-endian, which is every supported target (`wasm32`, x86-64, aarch64). The function at `crates/ocelli-wasm/src/session.rs:2761-2780` is never executed by any test. Keep it only if a big-endian target is real, and name that target.

### N5, The `spare_plane` field doc says the next materialization restores into it, the reader path does not

`crates/ocelli-wasm/src/session.rs:183-187` says "the next materialization restores into it". `stored_samples()` at `:2335-2350` uses `get_or_init(Vec::new)` and never the spare. Only `take_stored_samples()` at `:2587-2595` uses `take_plane`. The `remember_u16_frame` doc at `:1751-1760` states the nuance correctly. Tighten the field doc to say the draw's materialization reuses it, the shared-borrow reader allocates beside it.

### N6, AC25's "no existing assertion is changed" is imprecise about the four F-323/F-324 edits

`.claude/plans/F-325-design.md:587` says no existing assertion is changed except the operator-approved `cpu-canvas.mjs` `ImageData` count. Four F-323/F-324 assertions were rewritten from `entry.samples()` to `restore_into` at `crates/ocelli-wasm/src/session.rs:7471-7473`, `:7521-7523`, `:7570-7572` and `:8125-8127`. The expected values are unchanged and the tests still fail under a one-word mutation, so no guarantee is weakened. Name the four edits in AC25, or say the assertion values are unchanged while the accessor changed.

## Verified clean

- Cache: `cargo test -p ocelli-cache --lib` 44 passed, 1 ignored. The compact tests `compact_word_admits_exactly_the_u16_range`, `compact_word_refuses_non_finite_and_signed_values`, `fallback_preserves_bits_and_order`, `capacity_reuse` and `u16_wire_entry_equals_new_compact` pass. `u16_roundtrip_all_values` passes unmutated and fails under a one-word U16 mutation.
- Session: the in-area `ocelli-wasm` session tests pass, 16 passed and 1 ignored (`resident_show_timing`). The u16 commit, the resident show, the stale-plane clear, the F-323 refusal and the F-324 carry all fail under the mutations listed in the Evidence table.
- The four edited F-323/F-324 tests still bite: a one-word U16 mutation fails `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one`, `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone`, `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` and `a_refused_recache_keeps_the_resident_entry_and_reports_only_refusal`. The edit is meaning-preserving.
- Render worker: the u16 route, the cache-only route, the length refusals and the three-samples-per-pixel case pass. A `sampleFormatOf` mutation to `"f32"` fails four tests.
- Bulk: the u16 route, the missing-export refusal, the odd-length refusal, the foreign-form refusal and the named-`f32` route pass.
- React: the key memo passes. The `same && false` mutation fails one test, the always-serialise mutation fails six.
- Cache doc: the `CommittedFrame` charge (`sample_count * 4` plus the mask and table holdings) matches `docs/lld/cache.md:539-543`. The u16 charge is the same 4 bytes per sample. A `/2` mutation fails two named tests.
- Size: `python3 scripts/pin_and_size_check.py --with-size` matches `docs/lld/build-targets.md:677-680` exactly and passes the budget.
- Batch numbers: `docs/lld/benchmarks.md:712-723`, `README.md:157-159` and `docs/lld/feature-availability.md:35` match the 2026-12-16 section of `/data/projects/ocelli/.claude/scratch/F-322-progress.md`.
- AC27: the added-line tag census is 0 `F-322`, 0 `F-323`, 3 `F-324`, 109 `F-325`, as the plan says.
- D-40: the transient `Uint8ClampedArray` view and `ImageData` wrapper are recorded, and `cpu-canvas.mjs`'s counts match the fresh-view design.
- The `ocelli-cache` `CommittedFrame` is `columns`, `rows`, `CompactSamples`, `sample_count`, `mask` and `voi_lut`, as `docs/lld/cache.md:533-543` says. `new_compact` compacts only when every sample passes `compact_word`, and `new_u16` takes the caller's `Rc` without an eligibility pass.
- The `show_resident` stale and miss branches leave the display as it was, and the hit branch clears the previous mask and VOI LUT before restoring the shown frame's own, as `docs/lld/cache.md:549-575` says.

## Limitations and handoff

- AC19 (ten stack modes), AC20 (boundary suite), AC21 (oracle) and AC23 (memory bounds) were not run. They are operator-host or GPU/browser evidence. AC18's `cpu-canvas.mjs` counts were read, not executed.
- AC24's numbers were verified against the recorded batch section, not re-measured. The review cannot establish the host, browser or load threshold.
- The verification receipt behind `docs/sprints/AS_BUILT.md`'s "Verification" line was not inspected, because `bin/ocelli.sh gate` was out of scope for this pass.
- The review tree is the index at `5b0ca350` plus the staged edits. Any remediation changes the tree and needs a fresh pass.
- The reviewer ran every mutation in `/tmp/opencode/f325-session` and deleted the copy, the target directory and the backups after the pass. The original tree was not modified.
- The author's identity cannot be established from a generated trailer alone. This pass is an independent review of the staged material, not a self-review.

## REPORT

F-325 pass 1, session, cache and packaging. 4 defects, 4 smells, 6 nitpicks. The blocking defects are the false absent-`sampleFormat` compatibility claim (D1), the AC17 eager-count mismatch (D2), the false AS_BUILT mutation-proof claim (D3) and the staged absolute-path `tools/bench/node_modules` symlink (D4). The smells are the missing resident-show "other frame" test (S1), the untested first-show warm wiring (S2), the untested absent-form seam (S3) and the overstated "drawn bytes identical" batch claim (S4). The bit-identity, charge, stale-plane, F-323 and F-324 guarantees are intact under mutation. The size numbers and the batch numbers match their records. The AC27 tag census matches. The review is bounded: the stack modes, the boundary suite, the oracle and the memory run were not executed.
