# F-242 review, S49 slice B, pass 4

**Reviewed**: HEAD `72f13a82` (slice B pass 3 test count wording) in worktree `ocelli-wt/f242`, `git diff HEAD~1`. `git write-tree` before and after the pass: `a0a006d77aceb20333359a67021a82625602744e`. Untracked `node_modules` and `tools/bench/node_modules` only, both present before the pass. Nothing in the tree was edited or committed. This record is the only file the pass wrote in the worktree.
**Reviewer**: Claude, independent of the slice and of passes 1 to 3.
**Result**: 0 defects, 0 smells, 0 nitpicks

The fix changes two sentences, `docs/lld/codecs.md:3226` and `.claude/plans/F-242-design.md:450`. The pass 3 record is also committed in HEAD.

## Commands and exits

`CARGO_TARGET_DIR=ocelli-wt/target-f242`.

| Command | Exit | Observation |
|---|---|---|
| `python3 scripts/prose_check.py` | 0 | voice rules clean over 2013 files |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN, 1 gate |

## Disposition of pass 3

| Pass 3 | Status | Evidence |
|---|---|---|
| D1 LLD said "Both tests", plan said "The tests are" | closed | LLD `:3226` now reads "The suite's one test carries" and plan `:450` "The test is `#[ignore]`d". True in the tree: `mpeg2_corpus_identity.rs` holds one `#[test]`, at `:283`, with the corpus `#[ignore]` reason at `:284` |

## Sweep of the remaining counts

Every count of the suite's tests or of clips in the LLD's `### AC7 and AC9 measured natively, S49 slice B` section (`:3196` on), the closing sentence of the step 7 bullet above it (`:3193-3194`) and the plan's `## Carried to S49` section was checked against the tree.

- "five colour" clips (LLD `:3193`, `:3199`, plan `:448`): `COLOUR_CLIPS` is five stems at `mpeg2_corpus_identity.rs:53-59`.
- "all 60 of 60 for every clip" (LLD `:3204`, plan `:448-449`) and "over all 60" in the divergence table's lead (LLD `:3259`): every MPEG-2 gold in `corpus/data/video_streams` has 60 `decoded_frames`.
- "the sixth MPEG-2 row" (LLD `:3212`): `corpus/manifest.tsv` holds six `video_mpeg2` rows, the sixth being `video_mpeg2_es_mono2.dcm`.
- "all six clips" (LLD `:3242`, plan `:443`): the `mpeg2_divergence` example lists six stems at `:40-45`, and its table holds six clips by three planes.
- "a second native decode ... the slice's first cut carried such a test" (LLD `:3214-3215`): history, consistent with one test remaining.
- "`bin/ocelli.sh gate corpus` runs the suite with `--ignored` beside the `ocelli-dicom` corpus test" (LLD `:3231-3232`, plan `:450-452`): the `corpus` arm at `bin/ocelli.sh:592-597` runs `cargo test -p ocelli-dicom --test corpus -- --ignored` and then `cargo test -p ocelli-codec --test mpeg2_corpus_identity -- --ignored`.

Observation, not raised: `codecs.md:3228` says "the convention of `crates/ocelli-dicom/tests/corpus.rs`'s corpus test", and that file holds nine tests, each carrying the same `#[ignore]` reason. The pass reads "corpus test" as the cargo test target `corpus`, which `gate corpus` names with `--test corpus`, and the sentence says nothing about how many tests are in it. So the singular is not a false claim. It sits outside this suite's own counts and was not asked about.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Counts

F-242 slice B pass 4: 0 defects, 0 smells, 0 nitpicks.

## Verdict

Clean. Pass 3's one defect is closed, and no other sentence in the swept sections counts the suite's tests or the clips wrongly.

## Limitations

- `cargo test`, `--ignored`, `gate corpus` and the `mpeg2_divergence` harness were not rerun, because the fix changes no code. Pass 3 recorded `cargo test -p ocelli-codec` green on the same test body.
