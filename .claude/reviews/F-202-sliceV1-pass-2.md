# F-202 slice V1, independent review pass 2: 0 defects, 1 smell, 4 nitpicks, verdict not clean

Reviewed tree: HEAD `05f2f617`, "F-202, slice V1 fix round 1, the LUT refusals pinned before decode and before the window, AC18 reading the session's own presentation, and AC17 telling a centre-only slot from a usable one", over the coordinator's plan-text commit `ab592cd6`. Read against pass 1 at `.claude/reviews/F-202-sliceV1-pass-1.md`, read whole, and the AC17 row at `.claude/plans/F-202-design.md:1800`.

## Defects

None. D1 and D2 are closed, see Verified clean.

## Smells

- **S1. AC17's slot rule is now pinned against a centre-only rule but not against its mirror, a width-only rule.** Mutation: `first_usable_window_index` (`crates/ocelli-dicom/src/frame_presentation.rs:353`) matches `(Some(_), Some(Some(_)))`, "the first slot holding a width". `cargo test -p ocelli-dicom --test frame_presentation` stayed green, 12 of 12, and `cargo test -p ocelli-wasm --no-default-features --features decode-worker` stayed green, 61 of 61. Restored with `git checkout`. Both fixtures put the asymmetry on the centre side only: centres `10\40` and widths `\400` in `remote_independent.rs:2288` to `:2289`, and centres `10`, `80` with widths empty, `20` in `frame_presentation.rs:317` to `:318`. So slot 0 always lacks the width and a rule that checks only the width also lands on slot 1. This is the same defect class as pass 1's S2, closed on one side. A slot holding a width and no centre, for example centres `\40` with widths `10\400`, in either suite would separate "holding both" from "holding a width".

## Nitpicks

- **N1.** The D1 tests' docs (`remote_independent.rs:2357` to `:2359` and `:2432` to `:2434`) say a two-against-one value count "leaves no pair". The resolver does not leave no pair, it refuses: `remote.rs:381` to `:382` returns `RemoteError::Attribute` when `centers.len() != widths.len()`. The same docs say so in the next clause ("refuses the pair under its own name `attribute`"), but in this file "no usable pair" means the fall to the automatic window (AC17's doc at `:2260` to `:2263`), which is a different outcome. The PS3.3 C.11.2.1.2 rule is that multiple values carry the same count in both attributes, which is what the refusal enforces.
- **N2.** AC18's added `assert_eq!(u32_at(facts, 28), 1, "the session drew LINEAR_EXACT")` (`examples/folder-viewer/tests/remote_route.rs:1939`) reads the record's function code, not the session, and repeats the assertion at `:1898`. Its message names what the `display_at` calls below it prove, not what it reads.
- **N3.** AC17's rewritten doc (`remote_independent.rs:2254` to `:2265`) drops the row's third decoy, "pairing by position after an empty slot", which the pass 1 doc named. "Both decoys" now covers two of the row's three. The fixture still separates it, as pass 1 recorded, only the doc no longer says so.
- **N4.** The coordinator's edited Where cell (`.claude/plans/F-202-design.md:2398`) reads "the drawn halves of AC1, AC2, AC18 and AC20 with AC18's whole Rust evidence in `examples/folder-viewer/tests/remote_route.rs` and `crates/ocelli-dicom/tests/frame_presentation.rs`", which binds `frame_presentation.rs` to the drawn evidence. That file holds the resolver-level rows (AC32's contradiction instance at `:127`, the slot rules at `:269` to `:340`), no drawn byte and no AC18 value. The "run with `--features decode-worker`" clause also cannot apply to `ocelli-dicom`.

## Verified clean

**Required 1, D1, the sequence refusals ahead of window and decode**
- Both fixtures now carry Window Center `40\80` beside Window Width `400` and an OW Pixel Data of 4 bytes. By hand: Rows 1 (`us(0x10, 1)`), Columns 4 (`us(0x11, 4)`), Bits Allocated 16, so the declared native frame is 1 * 4 * 2 = 8 bytes, and 4 is short. The value length 4 is even, so the element itself is well formed.
- Pass 1's mutation repeated: `presentation.sequences?;` removed from before the decode (`remote.rs:1102`) and re-added straight after `let window = presentation.window?;`. Both tests red, `left: Err(Decode)` against `VoiLut` and `ModalityLut`. Restored.
- Two further orderings, to see each refusal named separately: the check placed after the unpack and before the window read, both red with `Err(Decode)`. A window-first route, `presentation.window?` read ahead of the sequence check, both red with `Err(Attribute)`. Restored each with `git checkout`. So each of the two decoy routes answers under its own name and neither can pass.
- Citations: C.11.2.1.2.2 and C.11.1 for the two sequences, C.11.2.1.2 for the window pair, PS3.5 8.1.1 and PS3.3 C.7.6.3 for the native Pixel Data length. Apart from N1, each matches what the code does.

**Required 2, S1, AC18 reads the session's presentation**
- `committed_mono_session` returns the session, and `display_at` now takes `session.viewport().presentation()` and `session.viewport().view()`. The LINEAR comparison chain is the only one the test still builds, and it is labelled as the decoy.
- Mutation: `crates/ocelli-viewport/src/commands.rs:799` maps `VOI_FUNCTION_LINEAR_EXACT` to `VoiFunction::Linear`. Run 1: red at the drawn bytes, `[0, 64, 128, 255, 192]`. Run 2, with the drawn assertion turned into a print: red at the centre, bits 1124049820 (127.81955) against 1124007936 (127.5). Run 3, with the centre assertion also turned into a print: red at input 140, bits 1128250037 against 1128218624 (191.25). All three go red on their own. Both files restored with `git checkout`.
- By hand. LINEAR_EXACT, PS3.3 C.11.2.1.3.2, c 40, w 400: at 40, ((40 - 40) / 400 + 0.5) * 255 = 127.5. At 140, (100 / 400 + 0.5) * 255 = 0.75 * 255 = 191.25. Both are exact in binary32. LINEAR, C.11.2.1.2, c' = 39.5, w' = 399: at 40, (0.5 / 399 + 0.5) * 255 = 127.5 + 127.5 / 399 = 127.81955. At 140, (100.5 / 399 + 0.5) * 255 = 64.22932 + 127.5 = 191.72932. These agree with 127.8195 and 191.7293 and with the mutated readings.

**Required 3, S2, AC17's centre-only slot**
- `remote_independent.rs` now gives centres `10\40` and widths `\400`, and `frame_presentation.rs:307` adds `a_slot_holding_a_centre_without_a_width_is_not_usable`, centres `10`, `80` and widths empty, `20`, answering index 1.
- Pass 1's mutation repeated: `(Some(Some(_)), Some(_))` at `frame_presentation.rs:353`. Red in `a_slot_holding_a_centre_without_a_width_is_not_usable` (ocelli-dicom, 11 of 12) and in `independent_window_index_names_the_first_slot_holding_both` (ocelli-wasm, 29 of 30). Restored. The mirror rule is S1.

**Required 4, N1, N2 and the plan text**
- N1: the AC24 doc (`remote.rs:2877` to `:2886`) now says the test pins `parse_bounded`'s own counter and names `the_walk_runs_no_parse_and_refreshes_the_live_count` (`:2838`) as what refuses a re-parse. True on the tree.
- N2: the too-large test stages a second time over the same slot and asserts `Err(TooLarge)` again, then `stage_kind()` reads `Err(Staged)`. A one-shot refusal would now be red at the second assertion.
- D2: the Where cell now names `remote_route.rs` for AC1's, AC2's, AC18's and AC20's drawn halves. Its wording is N4.
- N3: "while each fixture's expected values were prepared before the implementation" agrees with `remote_independent.rs:1` and the progress note pass 1 cited.
- N4: the cell now names `remote_native_endian.rs` beside `remote_independent.rs`, matching the placement amendment at `.claude/plans/F-202-design.md:2807` to `:2811`.
- The rest of the diff: `committed_mono_bytes` is now a wrapper over `committed_mono_session` and keeps the RGBA length assertion, and the removed `View` import is no longer used. Nothing else new.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`, on the restored tree
- `cargo test -p ocelli-wasm`: 92 passed, 0 failed, 0 ignored.
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`: 61 passed, 0 failed, 0 ignored.
- `cargo test -p ocelli-dicom --test frame_presentation`: 12 passed, 0 failed, 0 ignored, one more than before, the new slot test.
- `cargo test -p ocelli-folder-viewer`: 646 passed, 0 failed, 0 ignored, `remote_route` at 14.
- `cargo clippy -p ocelli-wasm --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-dicom --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `python3 scripts/guard_census.py`: exit 0.
- `python3 scripts/prose_check.py`: clean over 2113 files.
- The test runs left a `target/` at the worktree root holding only `f216-runs/corpus-identity.txt`, which I removed.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
