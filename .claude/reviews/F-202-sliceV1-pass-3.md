# F-202 slice V1, independent review pass 3: 1 defect, 0 smells, 1 nitpick, verdict not clean

Reviewed tree: HEAD `3f513a46`, "F-202, slice V1 review pass 2, the width-only slot pinned beside the centre-only one, and the refusal and decoy comments made exact", over `05f2f617`. Read against pass 2 at `.claude/reviews/F-202-sliceV1-pass-2.md`, read whole.

## Defects

- **D1. The rewritten N4 Where cell (`.claude/plans/F-202-design.md:2398`) says "The ocelli-wasm rows run native with the default features and again with `--no-default-features --features decode-worker`". The first half is false on the tree.** Both fixture files open with `#![cfg(feature = "decode-worker")]` (`crates/ocelli-wasm/tests/remote_independent.rs:5`, `crates/ocelli-wasm/tests/remote_native_endian.rs:13`), and `default = ["render-worker"]` (`crates/ocelli-wasm/Cargo.toml:116`) does not enable `decode-worker`. Measured: `cargo test -p ocelli-wasm --test remote_independent --test remote_native_endian` under the default features runs 0 tests in each binary and reports ok. So a reader who follows the cell gets a green run with none of the hand-computed rows in it, which is the green-on-nothing class. The wording before this commit, "run with `--features decode-worker`", was true for these files and matches the plan's own command list at `:2285` (`bin/ocelli.sh test ocelli-wasm --features decode-worker`). Only the `ocelli-dicom` binding was wrong, which is what pass 2's N4 asked to move.

## Smells

None.

## Nitpicks

- **N1.** The two rewritten D1 doc lines (`remote_independent.rs:2359` and `:2435`) now run to 86 and 82 columns against the 72 to 74 of their paragraphs, so the wrap is broken, and the parenthetical repeats its own clause: "refuses the pair under its own name `attribute` (C.11.2.1.2, ... a value-count mismatch is refused as `attribute`)". The claim itself is true, see Verified clean. A parenthetical that gave the rule instead, both attributes carrying the same number of values, would say what the citation is for.

## Verified clean

**S1, the width-only slot**
- `a_slot_holding_a_width_without_a_centre_is_not_usable` (`crates/ocelli-dicom/tests/frame_presentation.rs:340`) gives centres empty, `80` and widths `40`, `20`, asserts slot 0's centre is `None` and its width is the bits of 40.0, and asserts index 1. It is the exact mirror of the centre-only case at `:307`.
- Against PS3.3 C.11.2.1.2.2 and the resolver's own doc (`crates/ocelli-dicom/src/frame_presentation.rs:340` to `:345`): the window pair is read as pairs, so a slot is usable only when both values are present, and the local default is the first such slot. The test asserts that and nothing beyond it.
- Mutation, width-only rule: `first_usable_window_index` (`frame_presentation.rs:353`) matching `(Some(_), Some(Some(_)))`. Red in `a_slot_holding_a_width_without_a_centre_is_not_usable` alone, 12 of 13, at the index assertion (`:363`). `ocelli-wasm` decode-worker stayed green, which is expected because its fixture only puts the asymmetry on the centre side, and the ocelli-dicom row now carries the mirror. Restored with `git checkout`.
- Mutation, centre-only rule: `(Some(Some(_)), Some(_))`. Red in `a_slot_holding_a_centre_without_a_width_is_not_usable` alone, 12 of 13, at `:336`, and in `independent_window_index_names_the_first_slot_holding_both`, ocelli-wasm 29 of 30. Restored with `git checkout`.
- So each new or existing slot test goes red for its own rule and only its own.

**N1, the value-count refusal**
- `resolve_frame_metadata` (`crates/ocelli-wasm/src/remote.rs:381` to `:382`) returns `RemoteError::Attribute` when `!centers.is_empty() && centers.len() != widths.len()`. The fixtures' `40\80` against `400` is two against one with centres present, so the docs' "refused as `attribute`" is what the code does. Wording is N1.

**N2, the repeated function-code assertion**
- The repeat at the old `:1939` is gone. The one assertion left is `assert_eq!(u32_at(facts, 28), 1, "window_fn LINEAR_EXACT")` at `examples/folder-viewer/tests/remote_route.rs:1898`, and the new comment ("pinned once, above") is true. The session's chain is still the one `display_at` reads.

**N3, the AC17 doc**
- The doc (`remote_independent.rs:2250` to `:2266`) again names the third decoy. Against the fixture, centres `10\40` and widths `\400`: pairing by position after compacting the empty slot pairs centre 10 with width 400, or meets a two-against-one count, and either outcome is a record distinct from centre 40, width 400, source 0, index 1. "Every decoy reads a record distinct from this one" holds.

**N4, the Where cell**
- `frame_presentation.rs` is now bound to "the per-frame resolvers' rows", which is what it holds (AC32's contradiction instance and the slot rules), and the `decode-worker` clause is now scoped to ocelli-wasm. The remaining false half is D1.

**The rest of the diff**: the pass 2 report file itself and nothing else.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`, on the restored tree
- `cargo test -p ocelli-dicom --test frame_presentation`: 13 passed, 0 failed, 0 ignored, one more than pass 2, the new slot test.
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`: 61 passed, 0 failed, 0 ignored.
- `cargo test -p ocelli-folder-viewer --test remote_route`: 14 passed, 0 failed, 0 ignored.
- `cargo test -p ocelli-wasm --test remote_independent --test remote_native_endian`, default features, for D1: 0 tests in each binary.
- `cargo clippy -p ocelli-dicom --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `python3 scripts/prose_check.py`: clean over 2114 files.
- No `target/` appeared at the worktree root.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
