# F-242 step 7 native, independent review pass 4

Reviewer: independent microscope pass, adversarial, over GLM's fix round on pass 3. Nothing was fixed.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`.
- `git write-tree` gives **5e6ec2c86b489f0642d372a9d5ec51701cf88d69**, before the mutations and again after them. `git diff --stat` (worktree against index) was empty at the end.
- Diff `git diff 18291e72 5e6ec2c8`: 4 files, +65 and -28. The files are `tests/mpeg2_colour.rs`, `codecs.md`, `video_source.rs` and `video_upload.rs`.

## Commands

Run serially with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`. No browser suite was run.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 552 passed, 0 failed. That is pass 3's 551 plus the new `the_streams_own_matrix_is_classed_like_the_boxes` |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | The lib has 253 passed and 2 failed. The two failures are exactly the base-tree names `a_body_is_inflight_while_read_and_not_twice_once_cached` and `native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers`. Every other target is green |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | **101** | **red.** `clippy::expect_used` at `crates/ocelli-codec/tests/mpeg2_colour.rs:46`. See Defect 1 |
| `cargo fmt --all -- --check` | 0 | clean |
| `python3 scripts/prose_check.py` | 0 | clean over 1644 files |

## Pass 3 findings

| Pass 3 | Ruling | Status |
|---|---|---|
| Smell 1, the stream side of the classing is unpinned | 1 | **Closed in substance.** The new test `the_streams_own_matrix_is_classed_like_the_boxes` (`mpeg2_colour.rs:83-101`) covers all three cases the ruling names: stream 5 under colr 6 plays, stream 2 under colr 6 plays, and stream 2 under colr 1 is refused with `CONTRADICTS`. M6 is now killed. The tree it sits in fails clippy, though (Defect 1) |
| Nit 1, the LLD says wasm calls the rule today | 2 | **Closed in the LLD.** `codecs.md:2758-2759` now says the folder viewer calls the rule today and wasm will call it in slice 7d. The same present-tense claim remains in a doc comment (Nit 1 below) |
| Nit 2, the studio-range clamp has no test that could fail | 3 | **Closed in substance.** The test feeds `full_range: true`, and M1 is now killed. The construction it uses is the line clippy refuses (Defect 1) |
| Nit 3, the facts path turns a refusal into the default | 4 | **Closed.** The rule runs once, at `video_source.rs:189-193`. Its `Ok` value is stored in `mpeg2_colour` (`:84`, `:267`). The facts read it through `mpeg2_facts_colour(&self)` (`:294`). The free function that did `.ok().flatten()` is gone, and `video_upload.rs:588-589` calls the accessor. An `Err` now leaves prepare through `?` and is never stored, so it cannot become the PS3.3 default |

## The checks asked for

- **The stored choice is the value the conversion was built from, for both photometrics.** One `let mpeg2_colour` is computed for every MPEG-2 source before the photometric match. `YbrPartial420` maps that same value into `VideoColour`, field for field as the old wrapper did. `Monochrome2` passes `None` to the transform and still stores the choice. That matches the old facts, which ran the rule whatever the photometric. R1 shows the facts read the stored field.
- **Prepare still refuses both photometrics on a contradiction.** `mpeg2_stream_colour(config)?` runs before the photometric match and is not gated on the photometric. R3 gates it to `YbrPartial420` and is killed by `mpeg2_colour_comes_from_the_stream_alone`.
- **The facts JSON is unchanged for the existing cases.** Before this round, a source that had passed prepare got `stream_colour(...).ok().flatten()`, which is `Ok(x) -> x`, and prepare had already rejected `Err`. Now it gets the stored `x` from the same call on the same `config`. A non-MPEG-2 source still sends `config.colour`, because `mpeg2` is `Some` exactly when `codec == Mpeg2` (`:230-237`). `mpeg2_facts_name_the_stream_as_the_colour_source` passes unchanged.
- **Charge.** The new field is inside `size_of::<Self>()`. It is an inline `Option` with no heap, so no extra term is needed.
- **`as` casts.** The diff adds none.

## New findings

### Defect 1. The fix round's test fails clippy `-D warnings`, so the tree is red on the clippy gate

- **Where.** `crates/ocelli-codec/tests/mpeg2_colour.rs:46`, `..stream(matrix).expect("a stream description")`.
- **The cause.** The workspace sets `expect_used = "deny"` (`Cargo.toml:35`). `bin/ocelli.sh` runs `cargo clippy --workspace --all-targets -- -D warnings` (`:172`, `:781`), and that includes test targets. The test function already returns `Result<(), &'static str>`, so `.ok_or("a stream description")?` was available.
- **Failure scenario.** `gate --floor` and `gate --sprint` go red on clippy for this story, and the verify ledger cannot record the tree. The fix round reports cargo test green, but it was evidently not run through clippy.

### Nit 1. A doc comment still says that both targets call the rule today

- **Where.** `examples/folder-viewer/src/video_source.rs:497-498`, "The rule lives in `ocelli-codec`, beside `container_colour`, so both targets call one copy."
- **Failure scenario.** This is the same false present-tense claim that pass 3's Nit 1 fixed in `codecs.md`. `ocelli-wasm/src/video.rs` still refuses MPEG-2 and does not call `mpeg2::colour`. A reader of the wrapper believes wasm already applies D1.

### Nit 2. The LLD re-wrap leaves a stub line

- **Where.** `docs/lld/codecs.md:2760`, "unit table is", on a line by itself.
- **Failure scenario.** This is cosmetic only, a ragged paragraph in the as-built LLD after the Nit 1 edit. The sentence reads correctly.

## Mutations

Method:

- `mut.py` in the scratch directory saves the file and applies one exact replacement (the pattern count must be 1).
- It runs `cargo test -p ocelli-codec --test mpeg2_colour` and, or, `cargo test -p ocelli-folder-viewer --lib --no-fail-fast`, ignoring the two base failures by name.
- It restores the file from the saved copy and compares the bytes.
- At the end `cmp` against the pristine copies was identical for `colour.rs`, `video_source.rs` and `video_upload.rs`, and the tree hash was unchanged. No git checkout, restore or stash was used.

| # | Mutation | File | Result |
|---|---|---|---|
| M6 | The stream-side classing replaced by the raw matrix | `colour.rs` | **killed** by codec `the_streams_own_matrix_is_classed_like_the_boxes`. It still survives the fv lib, which the ruling did not ask for |
| M1 | The returned `full_range: false` deleted | `colour.rs` | **killed** by codec `the_streams_own_matrix_is_the_colour_and_the_range_is_studio`. It survives the fv lib, an equivalent mutant there because `headers.rs` always builds false |
| R1 | Stored choice is `mpeg2_colour: None` in the constructor (the stored-choice path) | `video_source.rs` | killed by `mpeg2_facts_name_the_stream_as_the_colour_source` |
| R2 | `YbrPartial420` converts with the merged `config.colour` and not the stored choice | `video_source.rs` | **survived**. It is equivalent in this tree. Where the two differ after prepare passes, the stream has no description and the box is 2, 5 or 6 at studio range, and every one of those selects BT.601, as `None` does. Not a finding |
| R3 | The rule gated to `YbrPartial420`, so a MONOCHROME2 contradiction is not refused | `video_source.rs` | killed by `mpeg2_colour_comes_from_the_stream_alone` |

## Counts

Defects 1, Smells 0, Nits 2. Pass 2's Defect 1 (the memory bound) was out of scope again this round and is still open.
