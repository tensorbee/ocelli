# F-242 step 7 native, independent review pass 3

Reviewer: independent microscope pass, adversarial, over GLM's fix round on pass 2. Nothing was fixed.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`, HEAD 5f74e39a.
- `git write-tree` gives **18291e723c5e68844365d34936022d34ede8d364**. I checked it again after every mutation, and `git diff --stat` (worktree against index) was empty at the end.
- Diff `git diff 73e285a3 18291e72`: 9 files, +324 and -60.

## Commands

Run serially with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`. No browser suite was run.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 551 passed, 0 failed. That is pass 2's 547 plus the 4 tests in `tests/mpeg2_colour.rs` |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | The lib has 253 passed and 2 failed. That is one more than pass 2's 252, the new `mpeg2_facts_name_the_stream_as_the_colour_source`. The two failures are exactly the base-tree names `a_body_is_inflight_while_read_and_not_twice_once_cached` and `native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers`. Every other target is green |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | clean |
| `cargo fmt --all -- --check` | 0 | clean |
| `npm run test -- --reporter=json` | 1 | 182 failed, and the base has 182. Compared by file and full name against pass 1's `vt-base.json`: 0 tests fail only here and 0 fail only on the base. The same 13 suites do not load because of `node_modules` build state, as passes 1 and 2 recorded. The 6 new tests are the ones from pass 1 |
| `python3 scripts/prose_check.py` | 0 | clean over 1644 files |

## Ruling 1: is the moved rule identical?

I compared the old `mpeg2_stream_colour` body at 73e285a3 with `colour.rs:37-64` plus the new wrapper at `video_source.rs:477-486`, branch by branch.

- **Matrix classing.** The `class` closure is copied character for character: `2 => None`, `5 | 6 => Some(6)`, `other => Some(other)`.
- **The source filter.** The old code filtered `config.colour` on `code_point_source == SequenceDisplayExtension`. The new code applies the same filter to the `stream` argument, and the wrapper passes `config.colour` as that argument.
- **The default.** `stream_class` is still `.and_then(class).unwrap_or(6)`. A stream with no description, or with matrix 2, therefore still means BT.601.
- **The refusal.** It is still `colr.full_range || class(colr).is_some_and(|m| m != stream_class)` on `config.container_colour`. A box with matrix 2 claims nothing, and a box with 5 agrees with a stream of 6. The string is still "container colour box that contradicts the MPEG-2 stream", now `CONTRADICTS`, and the wrapper maps it to `SourceError::Mpeg2`, so it is refused by name at prepare as before.
- **The range.** The old code built `VideoColour { full_range: false }` directly. The new rule sets `full_range: false` in the `ColourDescription` it returns, and the wrapper copies that field. The result is still false on every path.
- **The stream is the only source.** The only thing that leaves the rule is the filtered stream description or `None`. No field of the box reaches the result.
- **Callers.** `video_source.rs:184` is the only pixel-path caller. No copy is left in the folder viewer, and `ColourSource` is no longer imported there. The wasm target still refuses MPEG-2 at `ocelli-wasm/src/video.rs:938`, so it does not call the rule yet.

**Verdict: identical.** Mutations O4 and O6, run against the moved code, are each killed by both the new codec table and the folder viewer's end-to-end D1 test.

## Pass 2 findings in scope

| Pass 2 | Ruling | Status |
|---|---|---|
| Nit 4, the rule only in the folder viewer | 1 | **Closed.** See the section above |
| Smell 1, the facts name ColrBox | 2 | **Closed.** See below |
| Smell 2, O5 survives | 3 | **Closed.** O5 is killed by the 64 by 63 and 63 by 64 cases. M5, which drops the width term, is killed too |
| Nit 1, the 0.18 figure | 4 | **Closed.** `codecs.md:2787` and `serve.rs:11291` now say 0.1814, the measured gap |
| Nit 2, the 85-column line | 4 | **Closed.** Re-wrapped at `codecs.md:2739-2741` |
| Nit 3, the docs do not name the refusals | 4 | **Closed.** `README.md:326-328` and `more.html:184` each name both refusals, and both statements are true |
| Defect 1, the memory bound | 5 | Out of scope this round, not judged |

**Ruling 2, GLM's reading.** I judge it correct against the ruling.

- **How the merge works for MPEG-2.** `headers.rs:85-98` yields `colour: Some` only when the stream signals a description, and `code_points_signalled` is true in exactly that case. So `merge_colour`'s first arm (`mp4.rs:497`) can never fire for MPEG-2. The merged colour is either the stream's own description or, when the stream has none, the box's.
- **The rule's choice.** The rule keeps the stream's description, or `None` when the stream has none. Because `video_upload.rs:587-591` sends that choice for an MPEG-2 source, the box can no longer reach the facts.
- **The page.** With `colour: null`, `page.html:11308-11309` prints "applied BT.601 matrix from PS3.3 default (no stream colour description)" and "limited range from PS3.3 default". With the committed MP4, whose stream says 6, it prints matrix 6 from SequenceDisplayExtension.
- **Test coverage.** The new route test covers both cases. My M4, which reverts the facts to `config.colour`, is killed by it.

## New findings

### Smell 1. The stream side of the Table 6-9 classing is pinned by no test, so a change that refuses a valid file goes unseen

- **Where.** `colour.rs:47-49`, `stream_class = stream.and_then(|colour| class(colour.matrix_coefficients))`.
- **The gap.** Both tables use only streams of 1 and 6, plus no stream at all: `tests/mpeg2_colour.rs:41`, `:59-66` and `:88-96`, and `video_source.rs:1052-1102`. The "5 and 6 are one matrix" equivalence and "matrix 2 claims nothing" are tested only on the box side.
- **The mutation.** M6 replaces the classing with the raw matrix (`.map(|colour| colour.matrix_coefficients)`). It **survives** the codec suite and the whole folder-viewer lib.
- **Failure scenario.**
  - An MP4 whose MPEG-2 sequence display extension says matrix 5 (BT.470BG) and whose `colr` box says 6 is refused as a contradiction, although Table 6-9 makes them the same matrix.
  - A stream that says 2 (unspecified) under a `colr` of 6 is refused the same way, although the BT.601 that is applied agrees with the box.
  - No test goes red for either case.
- **Why it matters now.** The ruling asks for identical behaviour, and the rule now becomes the one copy that wasm will call. A case such as `stream(5)` with `colr(6, false)` playing, plus `stream(2)` with `colr(6, false)` playing and `colr(1, false)` refused, would pin it.

### Nit 1. The LLD states as present that the wasm target calls the rule

- **Where.** `codecs.md:2758-2759` says "the one copy both targets call, so the wasm target calls it rather than a second copy".
- **Why it is false today.** `ocelli-wasm/src/video.rs:938` refuses MPEG-2, and no wasm code references `mpeg2::colour`.
- **Failure scenario.** A reader of the as-built LLD believes the wasm path already applies D1. It should say that slice 7d will call it.

### Nit 2. The rule's studio-range clamp has no test that could fail

- **Where.** The unit test `the_streams_own_matrix_is_the_colour_and_the_range_is_studio` (`tests/mpeg2_colour.rs:44`) checks `!chosen.full_range`, but its `stream()` fixture already has `full_range: false`. So M1, which deletes `full_range: false` at `colour.rs:61`, survives every test.
- **Severity.** It is an equivalent mutant in the tree as it stands, because any `SequenceDisplayExtension` description is built with false at `headers.rs:96`. That is why this is only a Nit.
- **Why it is still worth a case.** `stream_colour` is now `pub` and is about to gain a second caller, and its doc comment calls the clamp "the rule's own claim". One input with `full_range: true` would make it testable.

### Nit 3. The facts path turns a refusal into "no description"

- **Where.** `mpeg2_facts_colour` (`video_source.rs:492-496`) recomputes the rule and uses `.ok().flatten()`, so an `Err` becomes `None`, which the page prints as "PS3.3 default".
- **Severity.** This is unreachable today: `source.mpeg2()` exists only after prepare has passed, and prepare calls the same rule on the same config.
- **Why it is still a risk.** It is a third evaluation of the rule, and it falls back silently to a false provenance. Storing the rule's choice at prepare, or using `debug_assert!` on the `Err`, would remove that fallback.

## `as` casts

The diff adds no `as` cast. Every `as` in the added lines is prose in a comment.

## Mutations

Method:

- `mut.py` in the scratch directory saves the file and applies one exact replacement (the pattern count must be 1).
- It runs `cargo test -p ocelli-codec --test mpeg2_colour` and, or, `cargo test -p ocelli-folder-viewer --lib --no-fail-fast`, ignoring the two base failures by name.
- It then restores the file from the saved copy, touches its mtime, and compares the bytes.
- At the end `cmp` against the pristine copies was identical for `colour.rs`, `video_source.rs` and `video_upload.rs`, and the tree hash was unchanged. No git checkout, restore or stash was used.

| # | Mutation | File | Result |
|---|---|---|---|
| O4 | `5 \| 6 => Some(6)` narrowed to `6` | `colour.rs` | killed: codec `a_box_that_agrees_or_claims_nothing_leaves_the_stream_alone` and fv `mpeg2_colour_comes_from_the_stream_alone` |
| O5 | Odd-size `\|\|` changed to `&&` | `video_source.rs` | killed: `an_odd_mpeg2_size_refuses_colour_at_open_and_plays_monochrome2` |
| O6 | The `colr.full_range` term set to `false` | `colour.rs` | killed: codec `a_box_that_contradicts_the_stream_is_refused_by_name` and the fv D1 test |
| M1 | The returned `full_range: false` deleted (the stream's own range passes through) | `colour.rs` | **survived** both suites (Nit 2, an equivalent mutant in the tree as it stands) |
| M2 | The `2 => None` arm deleted | `colour.rs` | killed: the codec agree test and the fv D1 test |
| M3 | The default `unwrap_or(6)` changed to `unwrap_or(1)` | `colour.rs` | killed: 2 codec tests, the fv D1 test and the new route facts test |
| M4 | The facts send the merged `config.colour` again | `video_upload.rs` | killed: `mpeg2_facts_name_the_stream_as_the_colour_source` |
| M5 | The odd-width term dropped from the size check | `video_source.rs` | killed: the odd-size test |
| M6 | The stream-side classing replaced by the raw matrix | `colour.rs` | **survived** both suites (Smell 1) |

## Counts

Defects 0, Smells 1, Nits 3. Pass 2's Defect 1 (the memory bound) is out of scope this round and is still open.
