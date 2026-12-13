# F-306 review, implementation, pass 11

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against base `b5a7ccc8` (F-304), staged tree `1215d9e5c0b9e1ad84fdc42f12b4682dbfd7854b`, 18 files. The changes against pass 10's tree `2490bb9c` are three files, confirmed with `git diff --stat 2490bb9c 1215d9e5`: the guide's Loading item 4 (D1), `anchor_problems` in `scripts/guide_census.py` (N2) and one test in `scripts/tests/test_guide_census.py`. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, read only. No tracked file and no index entry was written apart from this record. No browser test was run.
**Author / reviewer**: the pass 10 fixes were made by the orchestrator. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan, the guide or those fixes, and did not write passes 1 to 10.
**Result**: 0 defects, 0 smells, 2 nitpicks

Known and accepted, not counted: the two placeholders owed outside this story, F-301 AC24 and F-304 AC16, and the census's exit 1 on them without `--allow-pending`. Not re-derived, as pass 10 verified them: the `onReload` row, every F-304 fact except D1, the rebase and the anchors. Earlier passes settled the census design, the product claims, the purge table, the lifecycle paths and the whole-guide read.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the two placeholders and the two visible markers, nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 63 checked names, 5 example anchors, 2 placeholders allowed |
| `--target /data/projects/dicom-tools/frontend`, with and without `--allow-pending` | exit 0, and exit 1 on the placeholders only, target at the recorded HEAD, 146 non-test sources |
| `--allow-pending --example` on a scratch copy of `main.tsx` with one anchor mutated (`===` to `==`) | exit 1, the message names the scratch path the run read |
| `--allow-pending --example` on an absent scratch path | exit 1, "cites 5 example anchors and `<scratch path>` does not exist" |
| `--allow-pending --example` with a relative in-repo path, and with a relative path to the mutated copy | exit 0, and exit 1 naming the relative path as given, no exception |
| `test_a_problem_names_the_example_path_the_run_read`, module copied to scratch with `shown` mutated back to `EXAMPLE` | FAIL, green unmutated |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 55 OK, 1 skipped |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both, read from the exit code |
| `guard_probe.py --only guide-census.<id>` for the six probes | each exit 0 |
| `python3 scripts/sync_agent_skills.py --check` | exit 0 |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN |

## Changes since pass 10, verified

**D1, Loading item 4 (`docs/guides/legacy-cornerstone.md:112-114`).** The sentence now places the app and both workers under `/app/` and both glue files and both modules under `/vendor/ocelli-wasm/`. Against `packages/core/browser/stack-consumer.mjs:757-769`: the app matches `^/app/\?`, the workers `^/app/assets/stack-(decode|render)\.worker[^/]*\.js$`, the render glue and module `^/vendor/ocelli-wasm/ocelli_wasm(\.js|_bg\.wasm)$`, the decode glue and module the same under `/vendor/ocelli-wasm/decode/`. Each prefix in the sentence contains its files, and each pattern requires every hit to be 200. Fixed.

**N2, the anchor messages.** `anchor_problems` takes `path` (default `EXAMPLE`), computes `shown` relative to the repository only when the path is inside it, and uses `shown` in all three messages. `main` passes `args.example`. Executed above for an outside absolute path, an absent path and a relative path. None raises, each names the path read. The new test goes red when `shown` is mutated back to `EXAMPLE`. Fixed.

## Findings

### N1. Nitpick, carried from pass 10. Loading item 4 is a description in a numbered list of steps

`docs/guides/legacy-cornerstone.md:103`. Items 1 to 3 follow "With Ocelli:" and are things a port does. Item 4 describes F-304's template and what its runner proves. Nothing in it is false and a reader loses nothing, so it stays a preference. A paragraph after the list would read better.

### N2. Nitpick. Item 2's example path and item 4's template path differ

`docs/guides/legacy-cornerstone.md:74` and `:82-83` suggest `/vendor/ocelli/` "for example", and item 4 says the template copies to `/vendor/ocelli-wasm/`. Both are true, because item 2 offers an example, but a port copying from both items gets two names for one directory. Using the template's path in item 2's example would remove the choice.

## Challenged beyond the author's tests

- `--example` given as a relative path, which `is_relative_to(ROOT)` does not match because `ROOT` is absolute. The message names the path as given and nothing raises.
- The D1 sentence against each of the runner's seven patterns, including the `/vendor/ocelli-wasm/decode/` subdirectory, which the sentence's prefix covers.

## Not exercised

- Any browser run, including F-304's runner.
- F-304's AC16 and F-301's AC24, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
