# F-288 design review, pass 2

- File: `.claude/plans/F-288-design.md` (540 lines, read whole)
- sha256: `79641e0ee1446c82ac695abbee95ae2534fd9f8a53aebe02c710ae430b9aaf02` (shasum -a 256)
- Prior pass: `.claude/reviews/F-288-design-pass-1.md` (read whole, 11 defects, 6 smells, 3 nits)
- Branch: sprint/s49, read only. No repository file was edited and nothing was built.
- Reference tree: `tools/oracle/node_modules/@cornerstonejs/` core, metadata and dicom-image-loader at 5.8.2, a single copy of `@cornerstonejs/metadata` (find over node_modules returns one package.json)
- Judged against `.claude/commands/design.md`, CLAUDE.md and every lead ruling at plan lines 512 to 540 (binding)

## How the load path was checked

Besides reading the cited source, the refusal builder (`waveform-refusals.mjs` lines 15 to 57, extracted with sed into the scratch directory, not retyped) was run under Node 24 against the pinned `@cornerstonejs/metadata`: `naturalizePart10Buffer`, `buildEcgModuleFromInstance` plus `retrieveBulkData`, `isEcgInstance`, and the full typed chain after `registerDefaultProviders()` with `metaData.addMetaData(NATURALIZED, id, { part10Buffer })` then `metaData.get(ECG)` and `metaData.get(CALIBRATION)`. Results:

| Record | Observed in the pinned chain |
|--------|------------------------------|
| base `{}` | WaveformData is `[ArrayBuffer(3006)]`, three `Int16Array(501)` with `[0]=0`, `[250]=500`, `[500]=1000`, max 1000, `codeMeaning` `''` for all three, `isEcgInstance` true |
| R4 `extraBytes:-2` | channels I and II unchanged, channel III `[500]=0`, max 500 |
| R5 `extraBytes:2` | identical to base, length 501 each |
| R6 `groups:0` | `WaveformSequence` is `[]`, module builder returns null, `metaData.get(ECG)` returns `{modality, seriesDescription, sopClassUID}` with no `waveformData`, CALIBRATION undefined |
| R3 `groups:2` | `WaveformSequence` length 2, module built from group one, identical arrays to base |
| R7 `bits:32` | module has `waveformBitsAllocated: 32`, `retrieveBulkData()` returns `[]`, no console output |
| R8, R9 | arrays identical to base, `isEcgInstance` false for both |
| R10 `bothSkews` | channel items gain `ChannelTimeSkew` (003A,0214) and `ChannelSampleSkew` (003A,0215), module carries neither |
| CALIBRATION, base and R7 | `physicalDeltaX 0.002`, `physicalDeltaY 0.001`, `regionLocationMaxX1 501` |
| add path | `addMetaData(NATURALIZED, ...)` returns a Promise, which the page must await |

Re-derived draw values, from `ECGUtilities.js` 93 to 109 and 178 to 205 with the legacy `computeChannelScale` (`RenderingEngine/ECGViewport.js` 224 to 242): channel scale is shared across lanes through `maxRange`, `itemHeight = (max - min) * s * 1.25`, `baseline = yOffset + min * s` is the lane bottom. R1 plateau 500 of 1250 is 0.4 of the item above the baseline. R2 spike 1000 of 1250 is 0.8. R4 channel III item is 625 s, half the others, and its plateau sits at 500 of 625. R7 has no visible channels, so `channelScale` is 0, the grid returns early (`ECGUtilities.js` 136) and the canvas is background only. Every one of these matches the plan.

## Pass 1 disposition

| Pass 1 | Severity | Disposition | Evidence |
|--------|----------|-------------|----------|
| F1 builders run tests on import | Defect | Closed | Plan lines 92 to 101, 150 to 158, 298 to 305 and the lead ruling at 538 to 540 move the builders into `waveform-records.mjs` and put it in the write set (372 to 374). `tools/bench/src/viewer_work.mjs`, which the moved helpers need for `shortEl` and `longEl`, has no top-level side effect (grep of its top level shows only imports, constants and function declarations) |
| F2 rows cite ECGHelpers.js | Defect | Closed | `grep -n ECGHelpers` over the plan finds only the non-goal at 182 to 188 and the ruling at 528. Every row cites `ecgFromInstance.js`. `grep -rln "ECGHelpers\|getECGModule"` over the pinned packages finds only the file and its .d.ts |
| F3 AC8 warning | Defect | Closed | AC8 (line 286) expects no warning. Confirmed by the Node run of R7 |
| F4 AC7 null module | Defect | Closed | AC7 (line 285) expects a non-null module without `waveformData`. Confirmed by the chain run |
| F5 AC1 labels | Defect | Closed | AC1 (line 279) expects "Channel 1" to "Channel 3" through `getVisibleChannels()` and a `fillText` capture. Confirmed `codeMeaning ''` |
| F6 AC3 height | Defect | Closed | AC3 (line 281) states 0.8 and adds `max === 1000`, `data[0] === 1000` |
| F7 AC5 interleave | Defect | Closed | AC5 (line 283) matches the Node run exactly |
| F8 AC10 vacuous skew | Defect | Reopened | The fix added R11 with a misnamed tag (N1), compared against a base record the run never records (N2), and built by a composer that AC10's own rejection column disallows (N3) |
| F9 AC4 first group | Defect | Closed | R3b at lines 260 to 263 and AC4 (line 282) give an absolute plateau expectation of 500 against `groups[0]` (`ecgFromInstance.js` 108) |
| F10 invented quotation | Defect | Closed | Lines 113 to 118 quote the real note and label the rule as the plan's own. AC12 (line 290) cites "this plan's own rule" |
| F11 snapshot check | Defect | Closed | AC13 (line 291) and Tests (line 440) say manual read, per the lead ruling at 535 to 537 |
| F12 AC14 four of nine | Smell | Reopened | The list is complete and matches `bin/ocelli.sh` 70 and 359 to 368, but the fix added a false claim that all nine files import the shared builders (N4) |
| F13 class check scope | Smell | Closed | AC9 (line 287) scopes the claim to `setEcg` and records `isEcgInstance`, false for R8 and R9 in the Node run |
| F14 ECG_NEXT entry | Smell | Closed | Consumer row at line 207 and AC11 (line 289) name `setDisplaySets({ displaySetId })`, the fallback at `genericViewportDisplaySetAccess.js` 51 to 63 (verified), and the class or type record |
| F15 registration call | Smell | Closed | Approach step 2 (lines 309 to 310) names `coreInit()` then `dicomImageLoader.init(...)`. `init.js` line 10 calls `registerLoaders`, which calls both registers |
| F16 DPR pin | Smell | Closed | Approach step 3 (lines 328 to 335) pins DPR and the element size. `run.mjs` 504 verified |
| F17 AC6 mechanism | Smell | Closed | AC6 (line 284) states behaviour only and keeps the clamp as a source note |
| F18 line citations | Nitpick | Closed | Each listed citation is corrected. Two new small mis-citations are N7 |
| F19 AC1 showcase bytes | Nitpick | Closed | Line 271 cites `waveform.mjs` line 120 `(lane + .6) * h`, verified |
| F20 Tier C wording | Nitpick | Closed | Line 428 reads "each viewer draws there as it does on a GPU host" |

Closed 18, reopened 2 (F8, F12).

## New findings

### N1 Defect. R11 names the wrong skew tag, and the name as written makes AC10 vacuous again

Plan lines 264 and 288: "a nonzero Channel Sample Skew, (003A,0214) = `'0.1'`, which is 50 samples at 500 Hz".

Evidence: (003A,0214) is Channel Time Skew, in seconds, and (003A,0215) is Channel Sample Skew, in samples. The reader says so at `crates/ocelli-dicom/src/waveform.rs` lines 43 to 44 (`TAG_TIME_SKEW` 0x0214, `TAG_SAMPLE_SKEW` 0x0215), and the pinned naturaliser names them `ChannelTimeSkew` and `ChannelSampleSkew` in the Node run of R10. The value "0.1, which is 50 samples" is only true of the time skew. An implementer who follows the name writes (003A,0215) = `'0.1'`, a shift of 0.1 sample, which is 0.03 world units of the 151 unit `ecgWidth` (legacy `ECGViewport.js` 190 to 191) and is below a pixel. A reference that honoured that skew would draw the same canvas, which is the F8 defect again.

Fix: at lines 264 and 288 write "a nonzero Channel Time Skew, (003A,0214) = `'0.1'` seconds, which is 50 samples at 500 Hz", and state which channels carry it (every channel, or channel I only).

### N2 Defect. The base record that AC6 and AC10 compare against is not in the record set

Plan lines 247 to 267 define R1 to R10, R3b and R11. AC6 (line 284) and AC10 (line 288) compare R5, R10 and R11 with "the refusal builder's own base record, the same builder called with no case options". AC12 (line 290) asks for "one entry per record, R1 to R10 plus R3b and R11". The Tests row at line 439 says "ten records".

Evidence: no record id is given to the base record, and neither AC12, Verification (line 387) nor Tests (line 439) lists it. R1 cannot stand in, because it comes from the other builder (`waveform.mjs` 36 to 50, different UIDs, a MultiplexGroupLabel, no Units Code Meaning), which AC10 itself rejects. So the JSON carries no observation for the value three rows are compared with, and AC12 cannot confirm those rows are measured. The count "ten" also contradicts AC12's twelve.

Fix: name the base record, for example R0 = `waveform(0, 'Base', {})` from the moved refusal builder, add it to the record list, AC12, Verification line 387 and Tests line 439 (thirteen records), and say that R1's entry carries both its legacy pass and its ECG_NEXT pass.

### N3 Defect. R11 is compared by equality with a record from a different builder, which AC10 rejects

Plan lines 156 to 158, 266 to 267 and 304 to 305: R3b and R11 are composed by the driver "from the shared module's exported element helpers, so no existing case's bytes change". AC10's rejection column (line 288) names "a base record from a different builder, which would not isolate the skew".

Evidence: `waveform()` (`waveform-refusals.mjs` 31 to 57) has no option for a nonzero skew or a differing second group, and the plan forbids changing its body. So R11 is a second hand-written builder, and AC10's canvas equality between R11 and the base then holds only if that composer reproduces every other byte. Nothing in the plan checks that. The composer also needs `longEl` for the OW and OB elements (`waveform-refusals.mjs` 34 and 52), which the plan's export list (`u16`, `u32`, `el`, `sequence`) does not include. R3b is safe because AC4 uses an absolute plateau expectation.

Fix: in Approach step 3, require the driver to assert, before the run, that its composer with no variation returns bytes `Buffer.equals` to `waveform(i, title, {})` for the same index and title, and that R11 differs only in the added skew element. Add `longEl`, imported from `tools/bench/src/viewer_work.mjs`, to the helpers the module re-exports or the driver imports.

### N4 Defect. AC14 and Tests claim all nine gate-arm files use the shared builders

Plan line 292 says every listed invocation "passes unchanged on the same builders the driver imports from the moved module". Tests line 437 says the nine files are "all importing `tests/browser/waveform-records.mjs`".

Evidence: only `waveform.mjs` and `waveform-refusals.mjs` hold the moved builders. The other seven define their own: `waveform-readouts.mjs` line 31, `waveform-decimation.mjs` line 31, `waveform-boundary.mjs` line 40, `waveform-geometry.mjs` line 42, and so on (grep for `function waveform(`). Read literally, the rows ask an implementer to rewire seven tests onto the shared module, which would change their record bytes and contradict "no existing case's bytes change".

Fix: at lines 292 and 437 say that `waveform.mjs` and `waveform-refusals.mjs` import the moved builders, and that the other seven keep their own builders and run unchanged as the regression guard for the move.

### N5 Smell. AC8's empty-console expectation cannot hold for a whole-page console

Plan line 286: "The console is recorded and expected empty. If a warning appears, the run is on a path other than the one cited".

Evidence: `coreInit()` always writes one `console.log` (`core/dist/esm/init.js` lines 72, 76 or 78), whether WebGL is present or not, and `ready()` runs it before any record. A console capture spanning the page therefore fails AC8 on the correct implementation, and the row's own rule would misread that as a wrong path.

Fix: scope the AC8 capture to the R7 `render` call, from the naturalised add to the readback, and record init output separately as a header field.

### N6 Smell. AC2 and AC3 name a difference with no cited showcase half

Approach step 4 (lines 345 to 346): "A difference is named only when both halves are numbers or named codes". The showcase half paragraph (lines 269 to 275) names only the R1 plateau and the refusal codes.

Evidence: AC2 and AC3 feed the AC13 sentences "raw draw" and "fixed 0.001 calibration module", yet neither row cites a showcase number. One exists for the same R2 bytes: `waveform.mjs` lines 231 to 237 assert the caliper reads `'1 s, 2 mV'` from `stored1000*.002-1.5=.5mV`, and lines 252 to 253 place the baseline from minimum -1.5 over range 2. Without the citation, the plan's own rule blocks those two sentences, or they are written without a showcase half.

Fix: name `waveform.mjs` lines 231 to 237 and 252 to 253 as the showcase half of AC2 and AC3, in the paragraph at lines 269 to 275.

### N7 Nitpick. Small citation errors

- Line 279: Channel Label in `waveform.mjs` is line 38, not 37.
- Line 280: R2's own sensitivity and baseline are at `waveform.mjs` line 39, not lines 44 to 45 (those are comments).
- Line 221: the legacy records reset through `setEcg`'s `clearDisplaySets()` (`RenderingEngine/ECGViewport.js` line 177). The cited `removeAllData` at `GenericViewport/ECG/ECGViewport.js` 42 to 43 runs only on the ECG_NEXT pass.
- Line 472: `build-page.mjs` line 49 already lists three pages (`index.html`, `volume.html`, `bench.html`), so the ECG page is the fourth, not "a third page".

Fix: correct each one.

## Verified as stated

- Every expected value in AC1 to AC11 against the pinned source, and AC2, AC4 to AC9 also by execution (table above).
- Line citations: `ecgFromInstance.js` 11 to 34, 103 to 189, 192 to 216 and 221 to 227, `ECGUtilities.js` 13 to 49, 50 to 62, 82 to 84, 98, 100, 193 to 195, legacy `ECGViewport.js` 133 to 140, 176 to 195, 212 to 220, 224 to 242, 336 to 343, 352 to 366, 380 to 387, 391 to 425, generic `ECGViewport.js` 22, 23, 42 to 63, 191 to 227, `DefaultECGDataProvider.js` 4 to 12, `viewportTypeToViewportClass.js` 50 to 51 and 82 to 86, `init.js` 164 to 166, `BaseRenderingEngine.js` 179 to 209, `metaData.js` 100 to 102 (metadata) and 1 to 2 (core), `naturalizedHandlers.js` 30 and 46 to 56, `tagModules.js` 19 and 24 to 49, `isEcgInstance.js`, `wadors/register.js` 12, `wadouri/register.js` 17, `registerDefaultProviders.js` 33.
- Repository: `build-page.mjs` 49, 177 to 180 and 215, `server.mjs` 56, `run.mjs` 345 to 357 and 502 to 504, `app.mjs` 4 to 5 and 268 to 274, `waveform.mjs` 12 to 14, 42 to 45, 56 to 57, 60, 70, 75 to 81, 120, 1072, `waveform-refusals.mjs` 12 to 13, 15 to 28, 31 to 57, 68 to 79, 156, `bin/ocelli.sh` 70 and 359 to 368, `more.html` line 162 (the quoted pending sentence is present), `allocation.json` 6385, the S49 extract lines 34 to 36, `feature-availability.md` 223 to 231.
- No guard script, census or test pins the waveform builders or the More row's pending text.
- Three tier rows present, no deviation needed, F-285 not absorbed.

## Counts

Defects 4, Smells 2, Nitpicks 1. Pass 1: 18 closed, 2 reopened (F8 through N1 to N3, F12 through N4).

## Verdict

Not ready for approval, and the plan stays draft. The re-derivation from `ecgFromInstance.js` is now correct throughout, and execution of the pinned chain confirms every per-record expected value. What remains is in the two variants and the record set added by the fix round: R11 names the wrong skew tag in a way that can make AC10 vacuous again, the base record three rows compare with is never recorded, R11's equality rests on an unchecked second builder, and AC14 claims a shared-builder import that seven of the nine files do not have. Each fix is a sentence or two in the plan.
