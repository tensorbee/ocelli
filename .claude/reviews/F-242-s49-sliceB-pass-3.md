# F-242 review, S49 slice B, pass 3

**Reviewed**: HEAD `9d26f03b` (pass 2 count and wording fixes) in worktree `ocelli-wt/f242`, `git diff HEAD~1`. `git write-tree` before and after the pass: `8866afc79e5bd30b9bc21dca5a0a867b5569de69`. Untracked `node_modules` and `tools/bench/node_modules` only, both present before the pass. Nothing edited or committed.
**Reviewer**: Claude, independent of the slice and of passes 1 and 2.
**Result**: 1 defect, 0 smells, 0 nitpicks

The fix touches four sentences: `docs/lld/codecs.md:3193` and `:3221`, plan `:457`, and the test file's module doc `:14` and `assert_part10_digest` doc `:112-114`. The pass 2 record is also committed in HEAD.

## Commands and exits

`CARGO_TARGET_DIR=ocelli-wt/target-f242`.

| Command | Exit | Observation |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 591 passed, 0 failed, 1 ignored, the ignored one prints `ignored, requires the verified local corpus through bin/ocelli.sh gate corpus` |
| `rustfmt --edition 2024 --check crates/ocelli-codec/tests/mpeg2_corpus_identity.rs` | 0 | clean |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN, 1 gate |
| `python3 scripts/prose_check.py` | 0 | voice rules clean over 2012 files |

## Disposition of pass 2

| Pass 2 | Status | Evidence |
|---|---|---|
| D1 LLD said six clips | closed | `codecs.md:3193-3194` now reads "the five colour MPEG-2 corpus clips", matching `COLOUR_CLIPS` (`mpeg2_corpus_identity.rs:53-59`, five stems) and the section it points to (`:3199-3200`) |
| N1 Part 10 doc overclaimed | closed | `:112-114` now says the check pins the wrapper the gold describes and that the stream's identity is the earlier `clip_sha256` check. True in the tree: `open_clip` compares `clip_sha256` at `:85-94` and calls `assert_part10_digest` after it at `:95` |
| N2 "natively" read as the MPEG-2 file | closed | module doc `:14`, LLD `:3221` and plan `:457` now say "on a still frame" or "on a still MONOCHROME2 frame". True in the tree: `preview.rs:8718` posts `mono_frame(true)`, built by `image_module` (`:1764` on) with SOP Class `1.2.840.10008.5.1.4.1.1.2`, Photometric `MONOCHROME2`, 1 by 1, and asserts `X-Ocelli-Channels: 1` at `:8720`. The test name at `preview.rs:8673` matches all three citations |
| N3 gate corpus run time | not a claim, no action asked | |
| N4 surviving tie-break mutation | not a claim, no action asked | |

## Defects

### D1, the LLD says the suite holds two tests and the plan says "tests"

**Where**: `docs/lld/codecs.md:3226`, "Both tests in the suite carry `#[ignore = ...]`". Written in fix round 1 (`648701e1`, by `git blame`), the same round that deleted the native MONOCHROME2 test. The plan's AC7 bullet at `.claude/plans/F-242-design.md:450-451` has the same plural, "The tests are `#[ignore]`d with the corpus reason".
**What**: the suite holds one test, `every_colour_clip_in_a_shuffled_order_shows_frame_n_with_its_embedded_code_n` (`mpeg2_corpus_identity.rs:283-285`, the only `#[test]` in the file), and `cargo test -p ocelli-codec` reports 1 ignored. "Both" is false. Pass 2 missed it.
**Fix**: "The suite's one test carries" in the LLD, and "The test is `#[ignore]`d" in the plan.

## Smells

None.

## Nitpicks

None.

## Counts

F-242 slice B pass 3: 1 defect, 0 smells, 0 nitpicks.

## Verdict

Not clean. Pass 2's defect and both nitpicks are closed and every changed sentence holds against the tree. One stale plural from fix round 1 blocks. A pass 4 after the two-word fix.

## Limitations

- `--ignored`, `gate corpus` and the `mpeg2_divergence` harness were not rerun, because the fix changes no code and pass 2 recorded them green on the same test body.
- `video.mjs` and `preview.rs` were read, not executed.
