# F-288 implementation review, pass 2

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 89fd6df7 (F-288, fix round 1 for the implementation review). Fix round reviewed as `git diff HEAD~1`, story as `git diff HEAD~2`
- `git write-tree`: 5314d78e01e6f3e2f74ccc28236a0a3d7a2bd946, the same before and after the pass
- Reviewer: independent, Claude. Implementer: another model.
- End state: `git diff --quiet HEAD` exit 0. Each mutation was applied in place from a scratch backup, run, copied back and checked with `cmp`. Page mutations rebuilt page/dist before and after. The clean driver was rerun green last. tools/oracle/node_modules was left as the real copy and not staged.

## Commands and exits

| Command | Exit |
|---------|------|
| `npm run build:page` in tools/oracle | 0, 4 pages |
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" (run first and again last) |
| ensureViewerBinary release | 0 |
| waveform.mjs, waveform-refusals.mjs, waveform-readouts.mjs, waveform-decimation.mjs | all 0 |
| remote-waveform.mjs at F265_DPR=1 and F265_DPR=2 | both 0 |
| waveform-boundary.mjs, waveform-geometry.mjs, waveform-painters.mjs, waveform-lifecycle.mjs | all 0 |
| `bin/ocelli.sh gate guards` | 0, probe ecg-records.duplicate-id goes red as required |
| `bin/ocelli.sh gate lint` | 0 |
| `bin/ocelli.sh gate ci` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `bin/ocelli.sh gate types` | 0 |
| `cargo test -p ocelli-oracle` | 0 |

Browser suites ran serially with `F265_VIEWER_BINARY` set as bin/ocelli.sh lines 357 to 368 set it.

## Disposition of pass 1

| ID | State | Evidence |
|----|-------|----------|
| D1 | Closed | gate guards exit 0. The uniqueness refusal moved to tools/oracle/src/ecg-records.mjs with catalogue entry oracle.ecg-records and probe ecg-records.duplicate-id, which the census reports red under its mutation |
| D2 | Closed | more.html:162 now says the empty Int16Array is on ECG_NEXT and the legacy class has no scalarData field. The run printed next `Int16Array` length 0, legacy `hasScalarData false` |
| D3 | Closed | AC10 now checks the plateau's first white column. m13 re-run goes red, measured 58 against expected 0 |
| D4 | Closed | AC11 asserts `next.type === "ecgNext"` and legacy `"ecg"`. m3 re-run goes red on AC11 next draw |
| D5 | Closed | plan lines 268 and 591, ecg.mjs AC4 comment and the composer doc now say group two's final sample is 250. No "plateau 250" remains |
| D6 | Closed | `header.readyConsole` holds the two CornerstoneRender lines and the driver fails without one |
| D7 | Closed | more.html:162 says physicalDeltaX is one over the sampling frequency. Measured 0.002 at 500 Hz |
| S1 | Closed | m7 re-run is reported as "AC11 fake volume", the JSON holds all 13 records and 25 checks |
| S2 | Closed | AC3 uses the topmost sparse-white row per lane. m1 re-run goes red, measured 56, 256, 456 against 70.3, 270.3, 470.3 |
| S3 | Closed | AC1 full duration measures each plateau band's last white column (598, 598, 598 against 598.8) and records label centres 29, 229, 429 |
| S4 | Open, see S1 below | The capture is now render-scoped inside the page, but the pass 1 trigger, a late warning on the R7 path, still leaves AC8 green (mutation n1) |
| N1 | Closed | waveform-records.mjs resolves viewer_work.mjs through F265_REPO, all waveform suites green |
| N2 | Closed for AC1, a new instance in AC3, see N1 below |
| N3 | Closed | every expected band uses the hand-derived `expected.ratio` |

## Numbers against the new run

Every number in the plan table (.claude/plans/F-288-design.md lines 586 to 598), the plan's preamble (3854 bytes, the three ChannelTimeSkew paths undefined to 0.1, 25 checks), docs/lld/oracle.md section "ECG waveform comparison, F-288" and the more.html F-265 row was printed by this pass's run: ecgWidth 151, ecgHeight 151, channelScale 0.0362667, ratio 3.97351, baseline bands 196, 396, 596, plateau bands 126 to 129, 326 to 329, 526 to 529, first white column 0 against 0, last columns 598 against 598.8, label centres 29, 229, 429, fraction 0.4, item height 180.1, CALIBRATION 0.001, 0.002, 501, 65535, 32768, AC3 raw 1000, 0, 0, 1000, 501 and spike tops 56, 256, 456 against 55.89, 255.89, 455.89, AC5 bands 241, 441, 551 and plateau centres 173, 373, 483 with channel III max 500 and data[500] 0, R6 message `[ECG] No ECG waveform data for ecg-oracle:R6` with keys modality, seriesDescription, sopClassUID, R7 lengths 0 and empty console, isEcgInstance false for R8 and R9, AC11 types ecgNext and ecg, dimensions [501, 65536, 3]. The More row claims only measured differences (D14), with the caveat of S1 on "silently".

## Findings

### D1, Defect. The plan says the twenty-five checks are one per row of the table

- .claude/plans/F-288-design.md:582, "all twenty-five checks, one per row below". The table below has eleven rows (AC1 to AC11). The run printed 25 checks, for example AC1 alone has six.
- Smallest regression: delete "one per row below", or say the checks are grouped under the eleven rows.

### S1, Smell. AC8's "says nothing" does not see a deferred console message (pass 1 S4 not closed)

- tools/oracle/page/ecg.mjs:296 clears `window.__oracleEcgConsole` at the start of each renderRow and :393 to :398 copies it in `finally`. tools/oracle/src/ecg.mjs:931 uses only that copy.
- Mutation n1: `setTimeout(() => console.warn("late R7 warning"), 0)` in R7's `finally`. Expected red on AC8. Actual exit 0, 25 checks pass, and no record carries the warning. The fix moved a late message from the wrong record to no record. The in-page wrapper also never sees browser-emitted warnings or `pageerror` events, which the Playwright listener still collects at ecg.mjs:878 to 883 and then discards.
- Smallest regression: after each render, await a settle round trip and assert every Playwright console or pageerror message after the ready window is attributed to a record, so n1 goes red on AC8.

### Nitpicks

- N1. tools/oracle/src/ecg.mjs:525 to 526, `laneFloor` reads `baselineBands_[index - 1].last` before the `baselineBands_.length === 3` test, so a broken R2 draw crashes with a TypeError instead of writing a failed AC3 check. The same class as pass 1 N2.
- N2. scripts/guards/catalogue.py:17871 to 17872, "so the refusal fires on every run of the comparison". The check is evaluated on every run and the refusal fires only on a duplicate id.
- N3. docs/lld/oracle.md, the page paragraph says the readback is per-row counts of white, brown and yellow. It now also carries each row's first and last white column (tools/oracle/page/ecg.mjs:128 to 138).

## Mutation table

| ID | Mutation | Expected | Actual |
|----|----------|----------|--------|
| m1 | AC3 expected spike 1000 to 900 * channelScale (ecg.mjs:103) | red | red, AC3 spike position, tops 56 against 70.3 |
| m3 | page reports ECG_NEXT type as "ecg" (page/ecg.mjs:379) | red | red, AC11 next draw |
| m7 | AC11 expected scalarData length 0 to 1 (ecg.mjs:773) | red as AC11 | red, reported as AC11 fake volume, all 13 records written |
| m13 | R11 composed with samples 1 to 49 zeroed on every channel, preflight composer unchanged | red | red, AC10 R11 plateauStart 58 against 0 |
| n1 | page `setTimeout(console.warn)` in R7's renderRow finally | red | **green**, S1 |

## Counts

F-288 pass 2: 1 defect, 1 smell, 3 nitpicks.

## Verdict

Not clean. Thirteen of fourteen pass 1 findings are closed and every survivor of pass 1 (m1, m3, m13) now goes red. Every gate and suite named is green and every published number was printed by this run. One false sentence in the plan and the console capture's blind spot for deferred messages remain.
