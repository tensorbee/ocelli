# S48 integration merge, independent review, pass 1

Reviewer: independent, adversarial. Nothing was fixed, staged, committed or reset.

## Tree

- `git write-tree` in `/private/tmp/ocelli-s48-integration` gives `eed3a6dc9a68b619769f3a2062595cfb64158518`, at the start of the review and again at the end. It matches the expected tree.
- HEAD is `c1dd2731`, whose tree is `5308fdd7`, the pre-resolution merge with markers.
- Step 1: base `9c6a1d40`, ours `7e6fd25e`, theirs `d15b8ec5`.
- Step 2: base `d78c0978`, s6 index tree `b45c910b`.
- Step 3: base `11404840`, GLM follow-ups tree `fcb33854`.

## Method

`classify.py` (in the scratch directory) compares the blob at base, ours, theirs, `5308fdd7` and `eed3a6dc` for every path in the union of the trees.

- Every file that only one side changed was checked by blob equality.
- Every file that both sides changed was put through `git merge-file -p ours base theirs` again. For the clean ones, `5308fdd7` and `eed3a6dc` were then checked against that result.
- Each of the 8 conflicted files was read hunk by hunk against both sides' diffs from base, with `5308fdd7` diffed against `eed3a6dc`.
- Steps 2 and 3 were checked by blob comparison. Where the step 3 file had also changed in step 1, `merge-file` was run again.

## Per-file merge verdict, step 1 (relative to base 9c6a1d40)

| Class | Files | Verdict |
|---|---|---|
| Ours only, merged blob == ours | 25: `ci/wasm-decode-size.json`, `ocelli-dicom/src/{conformance,parse}.rs`, `ocelli-dicom/tests/{conformance,part10}.rs`, `ocelli-wasm/src/remote.rs`, `ocelli-wasm/tests/remote_waveform.rs`, `docs/lld/{cache,feature-availability}.md`, folder-viewer `compare.rs`, `decode-worker.js`, `decode-worker.test.ts`, `lib.rs`, `page-remote.test.ts`, `page-waveform.test.ts`, `tests/browser/{compare,dicomweb,forget,metadata}.mjs`, `tests/{compare,preview}.rs`, `viewer-react/src/csp-policy.test.ts`, `packages/core/src/index.test.ts`, `scripts/source_provenance_check.py`, its test | preserved |
| Ours only, changed again in step 3 | 6: `ocelli-dicom/src/lib.rs`, `ocelli-dicom/src/metadata_rows.rs`, `ocelli-dicom/tests/metadata_rows.rs`, `docs/SOURCE-POLICY.md`, `docs/lld/dicom-ingest.md`, `docs/lld/dicomweb.md` | step 1 left ours' blob (`5308fdd7` == ours == step 3 base), and the final blob == the GLM follow-ups blob. Preserved |
| Theirs only, merged blob == theirs | 46: every mpeg2 codec file and test, the identity fixtures, `ci/wasm-mpeg2-size.json`, `corpus/manifest.tsv`, `ocelli-viewport/src/commands.rs`, `ocelli-wasm/src/{session.rs,video/query_engine.rs,video/video_glue.rs}`, `docs/lld/{build-targets,codecs,corpus}.md`, `video_upload.rs`, the `packages/core` video files, `scripts/{corpus_check,corpus_synth,guard_probe,video_corpus_audit,video_synth}.py`, `video_corpus_cases.json` and their tests | preserved |
| Theirs only, changed again in step 2 | `crates/ocelli-codec/src/video/mpeg2/headers.rs`, `crates/ocelli-codec/tests/mpeg2_session.rs` | step 2 base `d78c0978` == theirs == `5308fdd7`, and the final blob == s6's (`569228f5`, `d0662f35`). Preserved |
| Theirs only, out-of-hunk repair | `scripts/tests/test_decode_graph_check.py` | the only change from theirs is dropping the `decode-worker = []` normalisation in `manifest()`. All three tests keep their assertions. Preserved, see repair 1 |
| Both changed, clean auto-merge, `eed3a6dc` == `merge-file` result | `README.md`, `bin/ocelli.sh`, `crates/ocelli-wasm/Cargo.toml`, `eslint.config.js`, `held.rs`, `page-video.test.ts`, `page.html`, `use.html`, `scripts/tests/test_pin_and_size_check.py` | preserved. `page.html` has no duplicate top-level declaration on either side or in the merge |
| Both changed, clean, then changed in step 3 | `examples/folder-viewer/src/preview.rs`, `serve.rs` | `merge-file` of `5308fdd7`, base 11404840 and GLM's tree is clean and equal to the final blob. Preserved |
| Both changed, conflicted | `crates/ocelli-wasm/src/video.rs`, `more.html`, `video_source.rs`, `pin_and_size_check.py`, `decode_graph_check.py`, `scripts/guards/catalogue.py`, `ci/guard-probe-budget.json`, `docs/runbooks/guard-verification.md` | see the hunk verdicts below |

No path that neither side changed differs in the merge.

## Resolved hunk verdicts

1. **`crates/ocelli-wasm/src/video.rs:1594`, the `slice_copy` attribute.**
   - Ours had a doc paragraph, "S48 composition repair R3. Only the unit tests below call this...", and `#[cfg(test)]`.
   - Theirs had "Only the native tests call it, so the wasm32 lib build names it dead, the same way [`VideoSource::is_rust_producer`] is." and `#[allow(dead_code)]`.
   - Ours was taken, and that is correct. Every `slice_copy` caller (lines 6061 to 6383) is inside `mod tests` (lines 2979 to 9129). Ours also makes `RangeUsz` a `#[cfg(test)]` import at line 50, so theirs' unconditional `slice_copy` would not compile without tests.
   - The sentence that was dropped also gets the analogy wrong. `is_rust_producer` is dead only on the host, because the wasm32 glue at `video_glue.rs:409` does call it. `slice_copy` is dead on every non-test build.
   - Theirs' `is_rust_producer` keeps its own `allow(dead_code)` at line 1247. That is theirs' unchanged code and not something the merge did. **Correct.**
2. **`more.html:183`.** Ours' F-202 row ("Partial", Display draws a fetched DICOMweb instance) was put together with theirs' F-241/F-242 row (the long MPEG-2 sentence). Ours' F-202 text and theirs' MPEG-2 text both survive. The stale variant of each row was dropped: theirs' F-202 "Not yet" and ours' "MPEG-2 waits for F-242". Theirs' line-560 registry paragraph auto-merged and is present. **Correct.**
3. **`video_source.rs:526` and `:610`, the fixture core.**
   - The three function versions were extracted into a standalone binary (`scratchpad/integ-review-1/fixeq`). Bytes were compared over 18 input combinations (3 streams, 3 frame counts, 2 UIDs), with monochrome on and off.
   - Ours' `synthetic_video_instance` and `ordered_video_instance` give the same bytes as the merged ones. So do theirs' `synthetic_video_instance` and `synthetic_video_instance_as(.., false|true)`.
   - All wrappers are kept, and every caller from either side resolves. **Correct. Both fixtures are byte-unchanged.**
4. **`pin_and_size_check.py:812`.** The merge uses theirs' `for name in names` with the `{label}` message, plus ours' `"export function {name}("` paren check and its comment. `check_mpeg2_size` passes `"mpeg2", MPEG2_EXPORTS`, so the mpeg2 call gets the paren fix too. **Correct.** All `pins.mpeg2-*` and `pins.video-*` probes are red for their reason (below).
5. **`decode_graph_check.py:232`.** The skip set is `("video-worker", "decode-worker", "mpeg2-worker")`.
   - Ours' new inner refusal, "feature X enables decode-worker/video-worker from outside its route", would refuse theirs' `mpeg2-worker = ["video-worker"]`. That is why `mpeg2-worker` has to be in the skip set.
   - Theirs' exact-set assertion (`mpeg2 != ["video-worker"]`) is intact above it, so skipping it does not open a hole. **Correct.** The two comments were joined into one paragraph, see Nit 3.
6. **`scripts/guards/catalogue.py:11159`.** The order is theirs' `decode-graph.mpeg2-feature-set` and `decode-graph.mpeg2-feature-absent`, then ours' renamed `decode-graph.decode-worker-unpinned-crate`. Theirs' old `decode-worker-dicom-crate` is gone. No reference to it remains in `scripts`, `ci` or the runbook, which is right because ours deliberately replaced it. **Correct.**
7. **`ci/guard-probe-budget.json:331`.** `decode-graph` is 40, which is base 37 + ours 1 + theirs 2. **Correct**, and it equals the census.
8. **`docs/runbooks/guard-verification.md`.** It was regenerated. `guard_census.py --check-runbook` exits 0. **Correct.**

## GLM's out-of-hunk repairs

1. **The decode-worker normalisation was removed** from theirs' two mpeg2 probe mutations and their controls, and from `test_decode_graph_check.py:17`.
   - Keeping it would set `decode-worker = []`, which ours' `DECODE_FEATURES` exact-set check refuses. Every control would then go red, and the mutation would be red for two reasons.
   - Without it, the merged manifest is already clean, so each mutation is red for its mpeg2 reason alone.
   - Each of these exits 0, red for its declared reason with its control green: `guard_probe.py --profile floor --only decode-graph.mpeg2-feature-set`, `--only decode-graph.mpeg2-feature-absent` and `--only decode-graph.decode-worker-unpinned-crate`.
   - I also ran all 23 `decode-graph.*` and all 11 `pins.{mpeg2,video}-*` probes one at a time, and 0 of the 34 failed. **Correct.**
2. **The budget keys.**
   - I computed `census.catch_all_sites` directly. It differs from the recorded `entry_sites` in no key: corpus 51, video-synth 46, decode-graph 40. `constants_count` is 57 and the census declares 57.
   - `guard_census.py` exits 0 with "1740 refusal(s) in 103 file(s), all claimed ... 0 watched by nothing".
   - Corpus +2 over ours are theirs' `corpus_check.py:223` "mono8 category does not match the pixel module" and `:233` "monochrome video is only accepted under an MPEG-2 stream syntax". Both are asserted in `scripts/tests/test_video_corpus.py:222,251`.
   - Video-synth +24 are theirs' F-242 refusals in `scripts/video_synth.py`: field-picture rewrite, interlace probe, field DCT, MONOCHROME2, program stream and closed_gop. They are driven by sentence tables in `scripts/tests/test_video_synth.py`, for example lines 214, 312, 352 to 418, 437 to 444, 616, 646 and 699 to 752.
   - The numbers are right. See Smell 1 for how they were recorded.
   - Context: theirs' own tree fails `guard_census.py` on its own (exit 1). Its base had no `video-synth` entry, so in theirs these sites were unclaimed, and the corpus entry is reported as "grew from 46 to 51". Ours' tree passes (exit 0). The merge is what makes theirs' refusals claimed.

## Steps 2 and 3

- Step 2: `headers.rs` == s6 `569228f5` and `mpeg2_session.rs` == s6 `d0662f35`. The step 2 base equalled the step 1 merged blob, so these are s6's exact final comment text.
- Step 3: the final tree carries the GLM follow-ups tree's blob for all 8 files. Six are direct blob matches. `preview.rs` and `serve.rs` are clean three-way merges that equal the final blob. Their F-249 `headers_json_with_recorded_order` change and the new route test are present.

## Commands and exit codes

Every cargo command used `CARGO_TARGET_DIR=<scratchpad>/integ-target` and ran serially.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 576 passed, 0 failed |
| `cargo test -p ocelli-dicom` | 0 | 492 passed, 9 ignored |
| `cargo test -p ocelli-folder-viewer` | 0 | 588 passed, 0 failed |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 | 237 passed |
| `cargo test -p ocelli-wasm --features mpeg2-worker` | 0 | 257 passed |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` (the `test` gate's form) | 0 | 257 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | |
| `cargo clippy -p ocelli-wasm --all-targets --no-default-features --features video-worker -- -D warnings` | 0 | |
| `cargo clippy -p ocelli-wasm --all-targets --features mpeg2-worker -- -D warnings` | 0 | |
| wasm32 clippy, video-worker and mpeg2-worker, `--no-deps`, `web_sys_unstable_apis` (the `wasm` gate's form) | 0, 0 | |
| `cargo fmt --all --check` | 0 | |
| `python3 scripts/guard_census.py` | 0 | all claimed, 0 watched by nothing |
| `python3 scripts/guard_census.py --check-runbook` | 0 | |
| `python3 scripts/prose_check.py` | 0 | 1644 files clean |
| `guard_probe.py --profile floor --only <id>` for 34 decode-graph and pins probes | 0 each | |
| `npm run test` in the worktree | 127 | `vitest: command not found`, because the worktree has no `node_modules` |
| `npx vitest run` in a scratch `git archive` copy of `eed3a6dc`, using the main checkout's `node_modules` and local `@ocelli/*` links | 0 | 81 files, 1791 tests passed. This needed `packages/core` and `packages/react` `dist` built in the scratch copy. Before that, 13 and then 7 files failed with "Failed to resolve entry for package @ocelli/core or @ocelli/react", which is environmental |
| `bin/ocelli.sh gate lint` in the worktree | 0 | SKIPPED, because `node_modules` is absent. A skip is not a pass |
| `bin/ocelli.sh gate lint` in the scratch copy | 0 | ALL GREEN |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` in the worktree | 1 | 860 run, 1 error: `setUpClass (test_unreachable_injections.InjectionTable)`. It runs `npm run build`, which cannot run without `node_modules`. Environmental |
| The same in the scratch copy | 1 | same test. The scratch repo had no `HEAD` commit, so `packages/wasm` `stage.mjs` failed. Environmental |
| `-p test_unreachable_injections.py` in the scratch copy after a scratch-only commit | 0 | 1 test OK. This test builds the wasm packages itself, in the scratch copy |

There are no failing test names to compare with the composition tree. Every failure above was traced to the missing environment and passes once it is supplied.

## Findings

### Defect

None.

### Smell

1. **`ci/guard-probe-budget.json:388` and `scripts/guards/catalogue.py:14354`, `video-synth`.**
   - The count went from 22 to 46 by hand. The 24 F-242 refusals in `scripts/video_synth.py` are now claimed by ours' F-241 `video-synth` entry through `"*"`.
   - That entry's `spec`, `refuses` and `limit` text still describe only the F-241 identity-clip refusals. They name nothing about field pictures, interlace probes, field DCT, MONOCHROME2, program streams or closed_gop.
   - The census's own rule, which theirs' tree printed for corpus, is: "Add a probe for the new refusal, or declare why it needs none, and re-record in this diff so a reviewer sees the count move." The re-record happened without the declaration.
   - The refusals are driven, by `scripts/tests/test_video_synth.py`, which the entry already names in `covered_by`, so nothing is unwatched. The entry text is simply stale against what it now claims.
   - The `corpus` key at line 328 is the same shape at a smaller scale. That is +2, `corpus_check.py:223,233`, driven by `test_video_corpus.py:222,251`, with no note on the `corpus` entry at `catalogue.py:14183`.

### Nit

1. **The worktree has no `node_modules`.** `npm run test`, `gate lint` and `test_unreachable_injections` cannot run there, so the coordinator's `gate --sprint` will skip lint and fail that unittest unless `npm ci` runs first, or it runs from a tree that has the dependencies.
2. **`crates/ocelli-wasm/src/video.rs:1595`.** The kept R3 paragraph says "Only the unit tests below call this". That is accurate, but it sits after the `# Errors` section inside the doc block. That is ours' original placement and not a merge regression.
3. **`scripts/decode_graph_check.py:235`.** The two sides' comments are joined into one paragraph, "...not refused here. F-242. mpeg2-worker is the...". The story tag reads as a sentence fragment in the middle of the paragraph. Prose check passes.

## Housekeeping

- Importing `guards` and running the unittests in the worktree wrote ignored `__pycache__` files. I removed the ones my runs created, by timestamp: `scripts/__pycache__/{guard_census.cpython-314,corpus_check.cpython-312,video_synth.cpython-312}.pyc` and `crates/ocelli-codec/tests/fixtures/video/identity/__pycache__/`.
- The pyc files that were already there were left alone.
- No build directory was created in the worktree.

## Verdict

**Clean for merge integrity.** No side's change was lost or corrupted. Every one-side file equals its side's blob. Every clean both-side file equals a fresh three-way merge. Each of the 8 conflicted files keeps both intents. Steps 2 and 3 are carried exactly. All the build, lint, test and guard checks are green once the environment is supplied. Smell 1 is a catalogue-text and recording omission, not lost work, and it should be closed in the same diff or recorded as a known follow-up.
