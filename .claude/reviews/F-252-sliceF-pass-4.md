F-252 slice F pass 4: 0 defects, 0 smells, 0 nitpicks.

Confirming pass on commit fbacd27a (`git diff HEAD^ HEAD`), against pass 3 and "Lead rulings after slice F review pass 3, 2026-12-01", with the implementer's report at the tail of `t-252p/log.txt`. Scratch is `.claude/scratch/glm/rev-252-sF-p4` in the main checkout. Every mutation was restored with `git checkout` of its one file. The tree is clean apart from the existing untracked `.venv` and the two `node_modules`. No `target/` appeared at the worktree root.

## Commands run

| Check | Exit |
|---|---|
| `npm test` in tools/bench | 0 (535 tests, 529 pass, 6 skipped) |
| `node src/runners/viewer_cursor_stack_pair.mjs`, load average 3.6 | 0. Tier C. 4.3, 3.4, 3.3 ms |
| `node src/runners/viewer_cursor_mpr_preset.mjs` | 0. Tier C |
| `python3 scripts/bench_check.py` | 0 (24 subjects) |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `npm run test` | 0 (86 files, 2036 tests) |
| `bin/ocelli.sh gate docs` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `python3 scripts/guard_census.py` and `--check-runbook` | 0, 0. The runbook matches the catalogue |

## Rulings checked

### S1, closed

`viewer.cursor_stack_pair` declares `"tiers": ["C"]`. The definition says the stack route is tier C on every host and the subject declares the C row alone. The note says the runner fills the C row on every host and declares no A or B row to wait for. The A and B sentence is gone from both. `viewer.cursor_mpr_preset` keeps all three tiers.
- Mutation: stack tiers back to `["A", "B", "C"]` turns the registry row red.

### S2, closed

`cursorRunnerOutcome` is the one `{ value, detail, instrument }` builder, and both `runCursor` functions return through it. The record row:
- drives the builder for both subjects
- assembles the record the way `run.mjs` `main` does, with `subjectState` over the registry rows and the record-level `{ node, playwright, chromium }` instrument
- asserts the tier in `detail`
- runs one `acceptRecord` over both subjects
- runs `check_baseline` over both accepted entries, and the keyed shape is refused by name

`git diff c0f08638^ HEAD -- tools/bench/run.mjs` is empty. The row's comment and the guard limit describe what the row drives.

Mutations, each turning the record row red:
- builder value keyed by configuration
- MPR runner spreading the builder and overriding `value` with a keyed object
- stack runner doing the same
- builder detail forced to tier C, so the MPR detail tier is wrong

### S3, closed

The classifier pairs a draw only when the window has adopted a ticket and the draw's ticket equals it. A draw with no ticket ends the open window invalid, with the cause "a draw landed with no ticket, so no flight pairs it". A draw before the reply closes nothing. Each of these mutations goes red:
- removing the layer stamp: the stamp row and the falsy-flight row
- recording `ticket: undefined` on `drawn`: the same two rows
- restoring position pairing for ticket-less draws: the flight-only row
- not closing on a ticket-less draw: the flight-only row
- not tainting a ticket-less draw: the flight-only row
- pairing before the reply: the flight-only row

Both live self-tests pass. `takeCursorExchange` rejects any sample that is not valid, so real draws carry the ticket of the reply they answer.

### Nitpicks, closed

- N1: the plan diff touches only lines 239, 1109, 1219 to 1223 and 1411. Line 1221's "it starts" became "each starts" in the same renamed sentence, which the rename needs. The only remaining `viewer.cursor_sync` mentions are the pass-1 ruling (1472) and the pass-3 ruling (1494), which are history.
- N2: the stack pair's definition drops the worker-status clause, and the MPR preset keeps it. A row pins both, and putting the clause back turns it red.

### Nothing regressed, nothing recorded

- Pass 2 and pass 3 closures still go red under mutation:
  - removing the `kept === false` skip: 2 rows red
  - removing the ticket adoption: 13 rows red
  - pairing any flight's draw: 1 row red
- The commit writes no baseline, bench record, tolerance or ledger.
- The guard runbook is re-rendered from the catalogue, and `--check-runbook` passes.

## Observations, not counted

- One mutation survives every row. If the MPR runner passes the builder a `run` whose `figure` is already keyed (`run: { ...run, figure: { "mpr-preset": run.figure } }`), the row stays green. The text pin only checks that each runner returns through the builder, not what it passes in. This is a deliberately contrived edit, and every bypass that looks like pass 2's actual mistake goes red, so I am not counting it.
- `cursorWaitPage` succeeds once every expected cell has drawn since the baseline, whatever the ticket. Pairing by flight happens afterwards in `cursorExchangeSamplesOf`. So a draw from an older flight arriving after the baseline would end the wait early. That shows up as a named failure ("window never closed"), not as a wrong figure, and the runner waits for each exchange before the next move. It is a fail-loud property, not a fault.
