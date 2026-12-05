F-252 slice F pass 3: 0 defects, 3 smells, 2 nitpicks.

Reviewed commit ad46cd84 (`git diff HEAD^ HEAD`) against pass 2, the lead rulings after slice F review pass 2 (2026-12-01) and the implementer's report at the tail of `t-252o/log.txt`. Scratch is in `.claude/scratch/glm/rev-252-sF-p3` in the main checkout. Every mutation and probe edit was restored with `git checkout` of the one file it touched. The tree is clean apart from the existing untracked `.venv` and the two `node_modules`. No `target/` appeared at the worktree root.

## Commands run

| Check | Exit |
|---|---|
| Build chain: `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core` | 0 |
| `cursor.mjs` three times right after the chain, load average 7.4, 6.1, 5.7 | 0, 0, 0 |
| `npm test` in tools/bench | 0 (533 tests, 527 pass, 6 skipped) |
| `node src/runners/viewer_cursor_stack_pair.mjs` | 0. Tier C. 4.6, 3.3, 3.1 ms |
| `node src/runners/viewer_cursor_mpr_preset.mjs` | 0. Tier C. 57.3, 49, 49 ms |
| `node src/runners/viewer_mpr_plane_step.mjs` | 0. Tier C. 135.8, 72.9, 72.6 ms, 0 refusals, 0 stale |
| `node src/runners/viewer_mpr_first_plane.mjs` | 0. Tier C. 315.4 ms, 0 refusals, 0 stale |
| `python3 scripts/bench_check.py` | 0 (24 subjects) |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `npm run test` | 0 (2036) |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate packages` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `python3 scripts/guard_census.py` and `--check-runbook` | 0, 0. The runbook matches the catalogue |
| dupscan on `page.html` | 0, no duplicate top-level declaration |

## Rulings checked

### D1, closed

- `subjects.json` replaces `viewer.cursor_sync` with `viewer.cursor_stack_pair` and `viewer.cursor_mpr_preset`, placed after `viewer.mpr_plane_step`. Both are scalar, with dimensions `host`, `profile`, `tier`. The names follow the `viewer.<snake_case>` convention.
- `git diff c0f08638^ HEAD -- tools/bench/run.mjs` is empty.
- `rev-252-sF-p3/drive.mjs` builds each subject's record the way `run.mjs` `main()` does. It uses the registry, `resolveRun`, `subjectState`, `hostClass` and the record-level instrument. It then drives:
  - `acceptRecord` into a scratch baseline (`baseline-scratch.json`, never `ci/bench-baseline.json`)
  - `bench_check.py`'s `check_baseline` over that file, which returns `[]`
  - `compareRecord`, which reads `within` for the same value and `moved`/`worse` for a doubled value, for each subject
- Each runner returns `value: run.figure` and its own configuration's tier. See S2 for the shape of the row that is meant to pin this.

### D2, closed

`rev-252-sF-p3/delay.py` delays the held push by 1.5 s, gated to row 16's hold.
- With the fix in place, `cursor.mjs` passes (exit 0).
- With the delay in place and the first held-reply wait removed, the row now fails at once by name: "the first facts release for viewport 1 found no held reply to release". Before the fix it timed out after 15 s.
- Releasing viewport 99 instead of 1 fails by the same name.

### D3, closed

- `installMprHooks` forwards `...args` through `apply` and reads `vp` and `reply` from positions 0 and 4. That matches `page.html:18612` and `:18622`.
- The rest of the hook's record is unchanged, and so is the rest of `viewer_mpr_work.mjs`.
- These mutations each turn the `installMprHooks` row red:
  - forwarding three arguments
  - reading the reply from `args[2]`
- Both F-203 self-tests pass.

### S1, closed

The stack self-test calls `observeStackTier` and returns its tier, C, on the live page.

### S2, closed

The falsy flight's entry is marked `kept: false`, and the classifier skips a marked entry. Draws pair with the open window by ticket.
- Restoring the splice turns red both the splice row and the async-flight hook row.
- Removing the classifier's skip turns the same two rows red.
- Removing the draw's ticket check turns the pairing row red. So does removing the window's ticket adoption.
- Live check: with the classifier made strict, so a draw closes a window only when both tickets are known and equal, both cursor self-tests still pass. The page's real draws carry the ticket of the reply they answer.

### Nitpicks and `sendCursor`, closed

- N1: `instanceof CanvasRenderingContext2D`. Its row goes red under the truthiness check.
- N2: the paint wait also requires `viewports[0].seriesKey === volumeKey`.
- `sendCursor`: the unreachable `if (!flight) return;` is removed and a comment explains why. `cursorExchange` is `async` (`page.html:17182`), so behaviour is unchanged. `cursor.mjs` is green and the dupscan is clean.

### Plan, ledger, runbook

- The plan's diff is AC23 alone. It renames to the two subjects and changes "new subject and runner" to "the two subjects and their runners".
- The commit writes no baseline, bench record, tolerance or ledger.
- The guard runbook is re-rendered from the catalogue, and `--check-runbook` passes.

## Smells

### S1. The stack pair declares tiers A and B, which its tier read can never return

`viewer.cursor_stack_pair` declares `"tiers": ["A", "B", "C"]` with a `tier` dimension. Its definition and note say "the A and B rows are filled only by a run on a host that resolves them".

That cannot happen. `observeStackTier` returns the constant `"C"` on every host, because the stack route draws through the page's 2d raster whatever the adapter. Every other 2d-raster viewer subject declares `["C"]`: `viewer.scroll_rate`, `viewer.window_step`, `viewer.first_image` and the rest. D-07 makes "does not apply" an answer, and declaring rows that can never be filled is the wrong answer.

Fix:
- Declare `["C"]` and say the stack route is tier C on every host.
- Or state why A and B are listed.

### S2. The record row drives a hand-built record, not the shape the harness records

The row is `each cursor subject's record drives acceptRecord and the baseline check as a scalar`. It has three gaps.

- **It writes `instrument: { chromium, tier }` into the record and asserts `entry.instrument.tier`.** `run.mjs` never records that field. `runSubjects` keeps only `result.instrument.chromium` (`run.mjs:324-327`), and the record's instrument is `{ node, playwright, chromium }`. The tier reaches the baseline only through `detail.tier`. So "the stack pair's record carries the stack route's own tier" is asserted on a field that real records do not carry.
- **Only the stack scalar baseline and the keyed one go through `check_baseline`.** `mprBaseline` is built but never written or checked. The comment "accepts both accepted entries" and the guard limit's "drive each subject's record ... through `scripts/bench_check.py`'s baseline check" overstate what the row does.
- **No row reaches the runners' return.** With `runCursorMprPreset` changed to `value: { "mpr-preset": run.figure }`, which is pass 2's D1 shape on one subject, every row stays green.

My drive (`drive.mjs`) shows the real path works, so this is a pinning gap and not a live fault.

Fix:
- Build the record the way `run.mjs` does, reading the tier from `detail`.
- Write and check the MPR scalar baseline too.
- Ideally, factor each runner's `{ value, detail, instrument }` assembly into a pure function the row drives.

Observation, pre-existing and shared with F-203: no tier reaches `record.instrument`, and the baseline key is the host class and the subject. A figure from tier A and one from tier C on the same host class would therefore compare against each other. The ruling's "each with its own tier" holds in `detail` only.

### S3. The hook half of flight pairing is unpinned, and the limit claims it

The classifier pairs by ticket only when the draw carries one. A draw whose ticket is `undefined` "pairs as it did", by position. Two mutations each survive every row:
- removing `if (layer) layer.__cursorTicket = ticket;` from the `drawCursor` hook
- recording `ticket: undefined` on `drawn`

Either one silently returns the live run to position pairing. Nothing fails, because the legacy clause accepts it. The guard limit says the unit test drives "the wait's flight pairing of draws with the exchange whose ticket they answer". It drives only the classifier.

Fix:
- Add a hook row in which `drawCursor` with ticket N lands a glyph and the recorded `drawn` carries N.
- Or drop the unknown-ticket fallback, since no stored event log predates the ticket.

## Nitpicks

### N1. The plan's body still names `viewer.cursor_sync`

The plan still uses the old name at `F-252-design.md:239`, `:1109`, `:1219` and `:1411`, and in the pass-1 ruling at `:1470`. The implementer left them because the brief scoped the plan edit to AC23. Whether the approach sections follow is the lead's call. The pass-1 ruling paragraph is history and should stay.

### N2. The stack pair's definition keeps the worker-status invalidity

It still says "or a worker status refuses the exchange". The same definition says the stack route "spawns no volume worker", so this clause cannot apply to the stack pair.
