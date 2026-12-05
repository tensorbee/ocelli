# F-288 implementation review, pass 3

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 397a8af9 (F-288, fix round 2 for the implementation review). Fix round reviewed as `git diff HEAD~1`, story as `git diff HEAD~3`
- `git write-tree`: 0db2910b6e33810af499f815896732eae588ec5d, the same before and after the pass
- Reviewer: independent, Claude. Implementer: another model.
- End state: `git diff --quiet HEAD` exit 0, `git status --short` shows only the two untracked node_modules trees. Each page mutation was applied from a scratch backup, page/dist rebuilt, the driver run, the backup copied back, `cmp` clean, page/dist rebuilt again. The driver mutation n5 was restored the same way. tools/oracle/node_modules was left as the real copy and not staged. The clean driver was rerun green last with check details identical to the first clean run.

## Commands and exits

| Command | Exit |
|---------|------|
| `npm run build:page` in tools/oracle | 0, 4 pages |
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" (run first and again last) |
| ensureViewerBinary release | 0 |
| waveform.mjs, waveform-refusals.mjs, waveform-readouts.mjs, waveform-decimation.mjs | all 0 |
| remote-waveform.mjs at F265_DPR=1 and F265_DPR=2 | both 0 |
| waveform-boundary.mjs, waveform-geometry.mjs, waveform-painters.mjs, waveform-lifecycle.mjs | all 0 |
| `bin/ocelli.sh gate guards` | 0, probe ecg-records.duplicate-id red as required |
| `bin/ocelli.sh gate lint` | 0 |
| `bin/ocelli.sh gate ci` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `bin/ocelli.sh gate types` | 0 |
| `cargo test -p ocelli-oracle` | 0 |

Browser suites ran serially with `F265_VIEWER_BINARY` set as bin/ocelli.sh lines 357 to 368 set it. A first attempt at the two remote-waveform runs exited 1 with MODULE_NOT_FOUND because this reviewer's shell loop mangled the path. Both were rerun directly and exited 0. That was harness error, not a tree failure.

## Disposition of pass 2

| ID | State | Evidence |
|----|-------|----------|
| D1 | Closed | plan line 582 now says the checks are "grouped under the eleven rows below". The table has eleven rows and the run printed 25 checks |
| S1 | Closed for its named trigger, narrowed form open as S1 and D1 below | n1 now goes red on AC8 with `console: [{"type":"warn","text":"late R7 warning"}]`. Playwright console and pageerror messages are now attributed per record as `listenerConsole` and an orphan after the last record fails the run (n5 red). But AC8 does not read R7's `listenerConsole` (n2, n3 green) and a message deferred past one timer task lands on the next record (n6) |
| N1 | Closed | ecg.mjs computes `bandsOk` first and only calls `laneFloor` inside it |
| N2 | Closed | catalogue.py now says the check is evaluated on every run and the refusal fires on a duplicate id |
| N3 | Closed | docs/lld/oracle.md now names each row's first and last white column |

## Numbers against the new run

Every number in the plan table (.claude/plans/F-288-design.md lines 586 to 598), the plan preamble, docs/lld/oracle.md section "ECG waveform comparison, F-288" and the more.html F-265 row was printed by this pass's run: 13 records, 25 checks, composer 3854 bytes byte-equal, three ChannelTimeSkew paths undefined to 0.1, ecgWidth 151, ecgHeight 151, channelScale 0.0362667, ratio 3.97351, baseline bands 196, 396, 596, plateau bands 126 to 129, 326 to 329, 526 to 529, first white column 0 against 0, last columns 598 against 598.8, label centres 29, 229, 429, fraction 0.4, item height 180.1, channel names Channel 1 to 3, channel code meanings all empty, CALIBRATION 0.001, 0.002, 501, 65535, 32768 for R1 and R2, AC3 first 1000, mid 0, min 0, max 1000, length 501, spike tops 56, 256, 456 against 55.89, 255.89, 455.89, AC5 max 1000 and data[500] 1000 for I and II, max 500 and data[500] 0 for III, bands 241, 441, 551 and plateau centres 173, 373, 483, AC6 lengths 501, R6 message `[ECG] No ECG waveform data for ecg-oracle:R6` with keys modality, seriesDescription, sopClassUID, R7 lengths 0, empty scan and empty capture, isEcgInstance false for R8 and R9, AC11 types ecgNext and ecg, dimensions [501, 65536, 3], ECG_NEXT scalarData Int16Array length 0, legacy hasScalarData false, physicalDeltaX 0.002 at 500 Hz.

## Findings

### D1, Defect. The plan's AC8 row claims every deferred message is attributed to the record that caused it

- .claude/plans/F-288-design.md:301, "so a message the render defers is still this record's" and "The driver's Playwright listener attributes every console and pageerror message after the ready window to exactly one record and fails the run otherwise". The windows are one timer task deep (tools/oracle/page/ecg.mjs:399, tools/oracle/src/ecg.mjs:947 to 954).
- Mutation n6: R7 schedules `console.warn` at 30 ms. The run exits 0 and the warning is recorded in R8's `listenerConsole`, the wrong record, which is the pass 1 S4 class. Mutation n4: R11 schedules the same at 30 ms. The run exits 0 and the message is in no record and fails nothing.
- Smallest regression: scope both sentences to what is measured, a message emitted before the record's settle round trip completes, and say a later one is attributed to the window it arrives in or is not collected.

### S1, Smell. AC8's "says nothing" ignores the driver's own listener channel for R7

- tools/oracle/src/ecg.mjs:699 passes AC8 on `entry.console` alone, the page wrapper capture. `entry.listenerConsole` (ecg.mjs:953) is recorded and asserted by nothing per record.
- Mutation n2: R7 throws from a `setTimeout` in its render. The pageerror lands in R7's `listenerConsole` and AC8 passes, exit 0, although the plan's AC8 row says the driver expects no throw. Mutation n3: a warning deferred two timer tasks lands in R7's `listenerConsole` only and AC8 passes, exit 0. The clean run's R7 `listenerConsole` is empty, so the extra condition costs nothing today.
- Smallest regression: add `(entry.listenerConsole ?? []).length === 0` to AC8's pass and put it in the detail, so n2 and n3 go red on AC8.

## Mutation table

| ID | Mutation | Expected | Actual |
|----|----------|----------|--------|
| n1 | page, R7 `setTimeout(() => console.warn(...), 0)` at the top of renderRow's finally | red on AC8 | red, AC8 console holds the warning, exit 1 |
| n2 | page, R7 `setTimeout(() => { throw new Error(...) }, 0)` | red on AC8 | **green**, pageerror only in R7 listenerConsole, S1 |
| n3 | page, R7 warning deferred two timer tasks | red on AC8 | **green**, only in R7 listenerConsole, S1 |
| n4 | page, R11 warning at 30 ms | red, unattributed | **green**, collected nowhere, D1 |
| n5 | driver, `console.warn("orphan")` evaluated before the final orphan slice | red | red, "console messages attributed to no record", exit 1 |
| n6 | page, R7 warning at 30 ms | red on AC8 | **green**, attributed to R8, D1 |

## Counts

F-288 pass 3: 1 defect, 1 smell, 0 nitpicks.

## Verdict

Not clean. Every pass 2 finding except S1 is closed, and S1's named trigger n1 now goes red. Every published number was printed by this run and every gate and suite named is green. The console attribution sentence in the plan overclaims past one timer task, and AC8 still ignores the listener channel it now records. This is the third pass on the same console capture finding, narrowing each time.
