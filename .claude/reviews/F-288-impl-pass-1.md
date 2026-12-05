# F-288 implementation review, pass 1

- Branch: work/f-288-glm-s49, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f288
- HEAD: 9ee5c47e (F-288, measure cornerstone's ECG viewport against the showcase), reviewed as `git diff HEAD~1`
- `git write-tree`: 2dac689c2ee494f46e94f4ee9a51147d36f75243 (same before and after the pass)
- Reviewer: independent, Claude. Implementer: another model.
- End state: `git diff --quiet HEAD` exit 0. Every mutation was applied to the tracked file from a scratch copy, run, copied back and checked with `cmp`. The tools/oracle/node_modules symlink was replaced by a copy for the cargo run and then restored as the original symlink. page/dist was rebuilt from the unmutated page and the driver rerun green last.

## Commands and exits

| Command | Exit |
|---------|------|
| `npm run build:page` in tools/oracle | 0, 4 pages |
| `node tools/oracle/src/ecg.mjs` | 0, "13 records, 25 checks, all passed" |
| Byte identity, HEAD~1 in-file builders against waveform-records.mjs (12 comparisons: traceWaveform both forms, waveform R0 and all eight refusal cases, file, the case list deep-equal) | 0, identical |
| `node -e "import(waveform-records.mjs)"` | 0, no side effect, exports el, file, longEl, refusalCases, sequence, traceWaveform, u16, u32, waveform |
| `bin/ocelli.sh gate lint` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `bin/ocelli.sh gate types` | 0 |
| `bin/ocelli.sh gate ci` | 0 |
| `bin/ocelli.sh gate guards` | **1**, guard census |
| `cargo test -p ocelli-oracle` (node_modules copied in) | 0 |
| ensureViewerBinary release | 0 |
| waveform.mjs, waveform-refusals.mjs, waveform-readouts.mjs, waveform-decimation.mjs, remote-waveform.mjs at F265_DPR=1 and 2, waveform-boundary.mjs, waveform-geometry.mjs, waveform-painters.mjs, waveform-lifecycle.mjs, serially as bin/ocelli.sh lines 357 to 368 | all 0 |

Only waveform.mjs and waveform-refusals.mjs changed among the browser suites (`git diff HEAD~1 --stat`), so the other seven are unchanged.

## Checked and true

- The page reaches `ecgFromInstance.js`: the R1 ECG module keys are exactly that provider's shape (channelDefinitionSequence, multiplexGroupLabel, waveformBitsAllocated and so on), and R6 falls through to the tag module (modality, seriesDescription, sopClassUID).
- R1 runs first and an AC1 failure stops the run with only R1 in the JSON (mutation m10).
- Expected geometry is derived in `legacyLayout` from the cited formulas, not copied back. ecgWidth ceil(501 * 150 / 500) = 151, channelScale (151 - 15) / 3 / 1250 = 0.0362667, ratio 600 / 151 = 3.97351, plateau 72 px and spike 144 px above each baseline, R4 bands 241.5, 441.5, 551.5 and plateaus 173.5, 373.5, 483.5, all recomputed by hand and matching.
- Every number in the plan table and the LLD was printed by the run: 25 checks, 3854 composer bytes, the three ChannelTimeSkew diff paths, bands 196, 396, 596 and 126 to 129 and so on, fraction 0.40, item height 180.1, AC5 bands, R6 message and keys, R7 zero console, AC11 dimensions and types, constructed type ecgNext.

## Findings

### D1, Defect. gate guards is red

- tools/oracle/src/ecg.mjs:459, `throw new Error("record ids are not unique")`.
- Trigger: `bin/ocelli.sh gate guards`.
- Expected: green. Actual: "tools/oracle/src/ecg.mjs:459 is a refusal no catalogue entry claims". The census lists nothing else.
- Smallest regression: add the catalogue entry in scripts/guards/catalogue.py with a way to drive it red (a duplicated record id), or make the uniqueness assertion a `fail(...)` call if it is not meant as a guard.

### D2, Defect. The More row says the legacy getImageData carries an empty Int16Array

- examples/folder-viewer/src/more.html:162, "reports dimensions 501 by 65536 by 3 with an empty Int16Array payload on both viewport classes".
- Measured: legacy `hasScalarData false, scalarDataType null`, ECG_NEXT `Int16Array` of length 0. The plan table (line 598) and the driver's own check (`legacyVolume?.hasScalarData === false`) say the legacy body has no scalarData field at all, matching RenderingEngine/ECGViewport.js lines 391 to 425.
- Smallest regression: state the dimensions for both and the empty Int16Array for ECG_NEXT only, with no payload field on the legacy class.

### D3, Defect. AC10 cannot see a skew being honoured, so the skew claim is not measured

- tools/oracle/src/ecg.mjs:826 to 835 reuses `checkStandardDraw`, which compares y row bands only.
- Trigger, mutation m13: R11 rebuilt with samples 1 to 49 zeroed on every channel, the trace a 0.1 s offset draw would show (the plateau starting 50 samples late). Expected red. Actual exit 0, all 25 checks pass.
- The plan's AC10 says R11 makes "a reference that honours a nonzero skew ... actually excluded and the equality is not vacuous". The More row (line 162) says "a nonzero Channel Time Skew ... draw unchanged" as measured. The row check is invariant under any horizontal shift that keeps a plateau row above 80 percent white.
- Smallest regression: an x observable, for example the first column of the plateau band or a per-column comparison of R11's scan against R0's, with the mutation above going red.

### D4, Defect. AC11 does not assert the constructed class

- tools/oracle/src/ecg.mjs:845 to 862 records `next.type` and `constructorName` in the detail but never compares them.
- Trigger, mutation m3: the page reports `type: "ecg"` for the ECG_NEXT pass. Expected red. Actual exit 0.
- The plan's AC11 names "a remapped legacy pass reported as the ECG_NEXT class" as rejected. The plan table states "The constructed viewport type is ecgNext" as measured, but nothing gates it.
- Smallest regression: require `next.type === "ecgNext"` (and the legacy pass `type === "ecg"`) in the AC11 check.

### D5, Defect. R3b's second group is described as "plateau 250", which it is not

- .claude/plans/F-288-design.md:591 "group two at plateau 250", tools/oracle/src/ecg.mjs:58 to 59 ("the given list of plateau values") and :657.
- `composeRecord` uses the value at sample 500 only (`sample === 500 ? plateau : 500`), so group two keeps the 500 plateau and its final sample is 250. The plan's AC4 asked for "group two at a different plateau".
- The record still discriminates (mutation m2, groups swapped, goes red on AC4 R3b, because group two's max halves the range), so the defect is the prose and the parameter name, not the measurement.
- Smallest regression: name the option the final sample value and say "group two's final sample is 250".

### D6, Defect. The JSON does not carry the page's ready() console output

- docs/lld/oracle.md:1501 says the output names "the page's `ready()` console output". tools/oracle/src/ecg.mjs:986 and 995 take `readyMark` before `ready()` runs and store `slice(0, readyMark)`, which is the load-time output.
- Measured: `header.readyConsole` is `[]`. `coreInit()` always logs one CornerstoneRender line (core init.js lines 72 to 78), and that line appears in no header field and no record.
- Smallest regression: take the mark after `ready()` resolves and store `slice(before, after)`, then assert it holds the CornerstoneRender line.

### D7, Defect. The More row calls physicalDeltaX fixed at 1/500

- examples/folder-viewer/src/more.html:162, "fixed at physicalDeltaY 0.001 and physicalDeltaX 1/500 whatever the file's own sensitivity and baseline say".
- ecgFromInstance.js computes `physicalDeltaX = 1 / (samplingFrequency || 1)`. 1/500 is these records' sampling frequency, not a fixed value. Only physicalDeltaY is fixed.
- Smallest regression: "physicalDeltaY fixed at 0.001 and physicalDeltaX one over the sampling frequency".

### S1, Smell. The positive-control gate also catches AC11

- tools/oracle/src/ecg.mjs:1021, `check.ac.startsWith("AC1")` matches "AC11 next draw" and "AC11 fake volume".
- Mutation m7 (AC11 scalarData length 1): reported as "AC1 positive control failed: AC11 fake volume" and the JSON holds only R1. An AC11 regression is misreported as the positive control and hides every later row.
- Smallest regression: match `ac === "AC1"` or `/^AC1( |$)/`.

### S2, Smell. AC3's spike position check is one-sided

- tools/oracle/src/ecg.mjs:631 to 650. `spikeRows` holds every row with 1 to 15 white pixels, which is rows 56 to 597 because the vertical stroke runs from each baseline up to the spike.
- Mutation m1, expected spike at 900 instead of 1000: exit 0. Any spike reaching at least the expected row passes, so only a spike that is too short is rejected.
- Smallest regression: require the topmost white row of each lane within 2 of the expected spike top.

### S3, Smell. "AC1 full duration" checks label count, and its detail is null

- tools/oracle/src/ecg.mjs:558 to 563. The check passes on `labels.length === 3`, which says nothing about trace duration, and `labels.map(round2)` rounds band objects into `[null, null, null]` in the JSON.
- Duration is only implied by the 80 percent plateau threshold elsewhere.
- Smallest regression: measure the trace's last white column against the expected x of sample 500, and record band centres.

### S4, Smell. The per-record console capture is not scoped to its render call

- tools/oracle/src/ecg.mjs:1002 and 1011 slice by message count between `page.evaluate` calls. Measured: R0's capture holds the Canvas2D "Multiple readback operations" warning, which comes from R1's two readbacks, delivered after R1's evaluate resolved.
- A late warning on the R7 path would therefore land in R8 and AC8 would pass. (A synchronous `console.warn` in R7, mutation m6, is caught.)
- Smallest regression: collect console inside the page for each render, or await a page round trip before taking the slice.

### Nitpicks

- N1. examples/folder-viewer/tests/browser/waveform-records.mjs:11 imports viewer_work.mjs relatively, while both test files still resolve their other imports through `F265_REPO`. Byte identity holds today.
- N2. tools/oracle/src/ecg.mjs:542 and 544 index `baselineBands_[0]` and `plateaus[0]` without a guard, so a broken R1 draw crashes with a TypeError instead of writing the JSON.
- N3. tools/oracle/src/ecg.mjs:477 feeds the measured renderRatio into the expected band start. It matches the hand value today (3.97351).

## Mutation table

| ID | Mutation | Expected | Actual |
|----|----------|----------|--------|
| m1 | AC3 expected spike 1000 to 900 * channelScale | red | **green**, S2 |
| m2 | R3b groups [1000, 250] to [250, 1000] (cornerstone input) | red | red, AC4 R3b |
| m3 | page reports ECG_NEXT type as "ecg" | red | **green**, D4 |
| m4 | expected plateau 500 to 450 * channelScale | red | red, AC1 and AC11 |
| m5 | AC2 expected physicalDeltaY 0.001 to 0.002 | red | red, R1 and R2 |
| m6 | page `console.warn` in the R7 render | red | red, AC8 |
| m7 | AC11 expected scalarData length 0 to 1 | red as AC11 | red, but reported as the AC1 positive control and the run stopped at R1, S1 |
| m8 | R4 input four bytes short instead of two | red | red, AC5 both checks |
| m9 | AC5 expected ranges [1000, 1000, 500] to all 1000 | red | red, AC5 half lane |
| m10 | AC1 expected drawn labels I, II, III | red, run stops | red, JSON holds only R1 |
| m11 | AC7 expected message text changed | red | red, AC7 |
| m12 | R11 input replaced by a final-sample-500 record | red | red, AC10 R11 |
| m13 | R11 input with samples 1 to 49 zeroed, a 50-sample late plateau | red | **green**, D3 |

## Counts

F-288 pass 1: 7 defects, 4 smells, 3 nitpicks.

## Verdict

Not clean. The comparison is real, reaches the named cornerstone path, runs AC1 first, the builder move is byte-identical and every waveform suite passes. But gate guards is red, two More row sentences are false, two acceptance rows (AC10 skew, AC11 class) do not reject the wrong implementation they name, and the LLD names a ready() console field that the driver does not fill.
