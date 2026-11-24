# F-288 design review, pass 1

- File: `.claude/plans/F-288-design.md` (452 lines, read whole)
- sha256: `5b245a531be27c517fda614c9ac3d14798b58139bed5f02961b319c63f6f71f3` (shasum -a 256)
- Branch: sprint/s49, read only
- Reference tree: `tools/oracle/node_modules/@cornerstonejs/` core, metadata and dicom-image-loader, each `"version": "5.8.2"`
- Judged against `.claude/commands/design.md` (read whole), CLAUDE.md, the lead rulings at plan lines 442 to 452 (binding)

## Path the plan actually reaches

The plan loads each record through the NATURALIZED add path and then calls `setEcg(imageId)`. Read through the pinned source, that call reaches:

1. `core/dist/esm/utilities/ECGUtilities.js` 13 to 49, `loadECGWaveform`, which calls `metaData.get(ECG, id)` and `metaData.get(CALIBRATION, id)`.
2. `core/dist/esm/metaData.js` 1 to 2, delegating to `@cornerstonejs/metadata`.
3. ECG typed chain: `instanceLookup` (tagModules.js 19, priority 25000 and 60, priority 5000), then `ecgFromInstanceProvider` (ecgFromInstance.js 181 to 189, priority 4000), then the ecg tag module provider (tagModules.js 24 to 49, priority -1000).
4. `buildEcgModuleFromInstance` (ecgFromInstance.js 103 to 179) and its own `convertBuffer` (ecgFromInstance.js 11 to 34).

`dicom-image-loader/dist/esm/imageLoader/wadors/metaData/ECGHelpers.js` is reached by nothing. `grep -rn "ECGHelpers\|getECGModule"` over the four pinned packages finds only the file's own definitions. `wadors/register.js` and `wadors/metaData/*.js` never import it. Several findings below follow from this.

## Findings

### F1 Defect. Importing the builders runs the browser tests

Plan lines 132 to 135, 255 to 258 and 311 say exports are added, "Their bodies do not change", "No assertion in them changes".

Evidence: `waveform.mjs` line 1072 and `waveform-refusals.mjs` line 156 both end with an unconditional `main().catch(... process.exitCode = 1)`. `main` throws at once without `F265_VIEWER_BINARY` (waveform.mjs 56 to 57, refusals 68 to 69), and when that variable is set it starts the full showcase viewer. Both files also top-level-await imports of `tools/bench/src/viewer_work.mjs` and `aspect.mjs` (waveform.mjs 12 to 14, refusals 12 to 13). The refusal `cases` list sits inside `main` (refusals lines 70 to 79), so exporting it means moving code out of `main`. If the driver imports either file, its exit code is set to 1 or a second viewer starts.

Fix: move the two builders and the cases list into one new side-effect-free module, for example `tests/browser/waveform-records.mjs`. Both tests and the driver import it. Name that file in Scope and in the write set, and state that the tests' builder bodies move without changing. Otherwise guard each `main()` with an entry-point check and say so. Either way, run AC14 over the moved builders.

### F2 Defect. Most rows cite code that never executes

Plan lines 238 to 245 (AC3 to AC10) cite `ECGHelpers.js` for the TAG table (4 to 16), `getECGModule` (144 to 147), the `Math.min` clamp (30 to 31), the zero-filled `Int16Array` (33) and the warning (47 to 48).

Evidence: see "Path the plan actually reaches". The code that runs is `ecgFromInstance.js`: the clamp is at line 17, the allocation at line 19, first group at line 108, field reads at 109 to 123, and the unsupported-form return at line 33. A row that hand-derives its expectation from unreachable code is not derived from the code it measures. F3 and F4 are two places where the two copies disagree.

Fix: cite `ecgFromInstance.js` in every row from AC3 to AC10. Add a sentence saying that `ECGHelpers.js` is unreferenced in the 5.8.2 dist, so it is out of scope.

### F3 Defect. AC8 expects a warning that never fires

Plan line 243 says the loader warns "Unsupported waveform format", and the recorded console warning is the row's observation.

Evidence: `ecgFromInstance.js` line 33 is a bare `return [];` with no `console.warn`. Only the orphaned `ECGHelpers.js` line 47 warns. On the plan's own path, R7 produces no console output.

Fix: AC8 expects no warning, no throw, every `channel.data.length === 0`, and an empty lane scan. Record the console as empty and name the difference as "silent empty draw". If a warning appears, the run is on a path other than the one cited.

### F4 Defect. AC7 says the ECG module is null, and on this path it is not

Plan line 242 says that for R6 (zero groups) "the ECG module resolves to null", citing `getECGModule` at ECGHelpers.js 144 to 146.

Evidence: `buildEcgModuleFromInstance` returns null (ecgFromInstance.js 106 to 107), and the provider then returns `next(...)` (line 188). That is the ecg tag module provider (tagModules.js 24 to 49 over `utilities/modules/ecg.js`, the nine study and SOP tags). It returns a non-null object of lower-camel tag values with no `waveformData`. The throw at ECGUtilities.js 15 to 17 still happens, so `outcome: "refused"` holds. The module value the page records (plan line 267) will not be null.

Fix: AC7 expects a non-null ECG module that lacks `waveformData`, then the throw message `[ECG] No ECG waveform data for <id>`. Cite ecgFromInstance.js 106 to 107 and 188, and tagModules.js 24 to 49.

### F5 Defect. AC1 expects labels cornerstone does not draw, read by OCR the harness lacks

Plan line 236 says "plus the lane labels I, II, III read from the drawn text".

Evidence: both builders write the labels as Channel Label (003A,0203) (waveform.mjs 38, refusals 37) and write no Channel Source Sequence (003A,0208). Cornerstone reads only `ChannelSourceSequence[0].CodeMeaning` (ecgFromInstance.js 117 to 119, giving `''`), and `loadECGWaveform` falls back to `` `Channel ${index + 1}` `` (ECGUtilities.js 24 to 26). Cornerstone therefore labels the lanes "Channel 1", "Channel 2" and "Channel 3". This is itself an unrecorded named difference. Separately, a canvas byte readback cannot recover label text without OCR, which the plan does not provide.

Fix: AC1 expects the names "Channel 1" to "Channel 3". Observe them through `viewport.getVisibleChannels()` (RenderingEngine/ECGViewport.js 212 to 217) and through a `fillText` capture like the one waveform.mjs already uses (lines 75 to 81). Add "Channel Label (003A,0203) unread" to the AC13 measured list.

### F6 Defect. AC3's spike height is wrong by the cited formula, and the row cannot reject a sensitivity-only calibration

Plan line 238 says R2's "stored-1000 spike reaches the full lane height above the baseline".

Evidence: for R2 the minimum is 0 and the maximum is 1000 (`computeECGMinMax` starts both at 0, ECGUtilities.js 50 to 62). That gives `itemHeight = 1000 * s * 1.25` (line 98), `baseline = yOffset + 0` (line 100) and spike `y = baseline - 1000 * s` (line 195), so the spike reaches 1000 / 1250 = 0.8 of the lane, not all of it. Also, `computeChannelScale` (ECGViewport.js 230 to 241) normalises by range, so a reference that multiplied by sensitivity 0.002 and skipped the -1.5 baseline would draw the same geometry. The pixel scan rejects only the baseline offset.

Fix: expect 0.8 of `itemHeight`, derived in the row. Add a non-geometric observable: `viewport.getWaveformData().channels[i].max === 1000` and `.data[0] === 1000` (ECGViewport.js 218 to 220). That rejects any calibrated value array, sensitivity included.

### F7 Defect. AC5's truncation expectation ignores interleaving

Plan line 240 says R4 "draws the declared 501 samples with each channel's last sample read as zero". The observation is "the drawn trace's final x position and the plateau row at the trace end".

Evidence: words are interleaved (refusals.mjs 46, `offset = 2 * (sample * 3 + lane)`). With 3004 bytes, the loop at ecgFromInstance.js 22 stops before offset 3004, which is only channel III, sample 500. Channels I and II keep their final 1000. Channel III's maximum falls from 1000 to 500, its `itemHeight` halves (ECGUtilities.js 98), and its plateau rises to 500 / 625 = 0.8 of that lane. The final x position is `500 * ecgWidth / 501` (line 194) whether or not data is missing, because the `Int16Array(numberOfSamples)` length is fixed (line 19). So that observable cannot detect truncation.

Fix: per-channel expectation. I and II are unchanged, and III has `data[500] === 0`, max 500 and a lane half as tall. Observe through `getWaveformData()` and the lane scan. Drop the final-x observable.

### F8 Defect. AC10 cannot reject a reference that applies skews

Plan line 245 says R10 "draws exactly like R1, because neither skew tag is read". Its wrong-implementation column is "Any claim that channel skews reach the reference draw".

Evidence: the both-skews record writes (003A,0214) and (003A,0215) as `'0'` (refusals.mjs 40). A reference that honoured either skew would shift the trace by zero, so the equality holds either way. design.md (Evidence feasibility) requires "a nonconstant synthetic input whose output changes under one parameter change". R1 also comes from a different builder (waveform.mjs: other UIDs, a MultiplexGroupLabel, no Units Code Meaning), so the "equal to R1" control is not the same builder's base record.

Fix: compare R10 with the refusal builder's own base record (`valid.dcm`, refusals.mjs 83, or index-matched options `{}`). Then either narrow the claim to "both forms present is not refused and draws unchanged", or add a cornerstone-only variant with a nonzero Channel Sample Skew (for example 0.1 s, which is 50 samples at 500 Hz) and expect an unchanged draw.

### F9 Defect. AC4 cannot tell "first group" from "some one group"

Plan line 239 says R3 "draws group one's three lanes ... and group two never appears", which supports the AC13 sentence "first group only".

Evidence: the builder repeats one identical group buffer (refusals.mjs 56, `Array.from({ length: options.groups ?? 1 }, () => group)`). A reference drawing the last group, or any single group, produces the same observation.

Fix: add a cornerstone-only R3b with two distinguishable groups, for example group two with two channels or a different plateau value. Expect three lanes at plateau 500 (ecgFromInstance.js 108). Alternatively, narrow the measured claim to "one group of three lanes, no refusal".

### F10 Defect. A quotation attributed to the allocation note does not exist

Plan lines 106 to 108 say: `The allocation note requires that "a named difference with no measurement is not acceptance"`. AC12 (line 247) calls this "the allocation note's own rejection".

Evidence: `docs/sprints/allocation.json` line 6385 reads "... Measure cornerstone3D 5.8.2's ECG viewport on the F-265 synthetic records against the showcase and record the named differences. F-285's first draw benchmark is separate. ...". `grep -rn "named difference with no measurement"` over docs, .claude/plans and .claude/scratch finds only this plan. Rule one requires quotation, not invention.

Fix: quote the actual note text and recast AC12's rejection as the plan's own decision.

### F11 Defect. The "existing More snapshot check" does not check the row

Plan line 248 (AC13), line 373 (Tests) says "The More row's sentences match the filled table ... via `scripts/prose_check.py` and the existing More snapshot check".

Evidence: the only tests that read `/more` are `examples/folder-viewer/tests/preview.rs` `more_and_use_are_static_pages` (759) and `more_says_what_the_page_keeps` (1345). Grepping preview.rs for `F-265`, `ECG and waveform` and `getImageData` finds no match against the row. `prose_check.py` checks prose style. Nothing compares the row with the table.

Fix: either add a check that pins the row's measured sentences (for example in preview.rs against the `data-features="F-265"` row), or state that AC13 is a manual read and drop the claim that a snapshot check proves it.

### F12 Smell. AC14 runs four of the nine waveform browser tests

Plan lines 249 and 326 to 327 list four tests.

Evidence: the viewer-browser gate arm runs waveform, waveform-refusals, waveform-readouts, waveform-decimation, remote-waveform at `F265_DPR=1` and `=2`, waveform-boundary, waveform-geometry, waveform-painters and waveform-lifecycle (`bin/ocelli.sh` 70 and 359 to 368). Under F1, the builder move touches files that several of these import or mirror.

Fix: make the focused check every waveform invocation in that gate arm, including both DPR runs of remote-waveform.

### F13 Smell. AC9 overstates "no class check"

Plan line 244 says "no class check anywhere in the loader", and AC13 says "no storage-class check".

Evidence: `metadata/dist/esm/displayset/isEcgInstance.js` 1 to 9 admits exactly five classes and excludes `...9.6.1` and `...9.1.4`. The plan's direct `setEcg` entry bypasses display-set routing. F-265's plan says the same at its line 624 ("the check lives in the display-set layer, item 13").

Fix: scope the claim to the `setEcg` entry. Record `isEcgInstance(naturalized)` for R8 and R9 (expected `false` for both) as a measured observation, and word the More row to match.

### F14 Smell. The ECG_NEXT entry point and the legacy class resolution are unnamed

Plan lines 175, 271 to 272 and 246 (AC11).

Evidence: the generic class has no `setEcg`. It loads through `setDisplaySets({ displaySetId })` (GenericViewport/ECG/ECGViewport.js 42 to 63), and the id falls back to itself (genericViewportDisplaySetAccess.js 51 to 62). Also, `ViewportType.ECG` builds the legacy class only while `config.rendering.useGenericViewport !== true` (init.js 164 to 166). Otherwise it is remapped (BaseRenderingEngine.js 179 to 209) and resolves to `ECGViewportLegacyAdapter` (viewportTypeToViewportClass.js 82 to 86).

Fix: name `setDisplaySets({ displaySetId: imageId })` for AC11. State that the page leaves `useGenericViewport` unset, and record the constructed class or `viewport.type` per pass so a remap cannot pass silently.

### F15 Smell. "Registered by default" names no registration call

Plan line 173.

Evidence: `registerDefaultProviders` runs only when `dicomImageLoader.init` calls `registerLoaders`, then wadors and wadouri `register` (wadors/register.js 12, wadouri/register.js 17). app.mjs does this at 268 to 274, after `coreInit()`.

Fix: Approach step 2 names `ready()` calling `coreInit()` and `dicomImageLoader.init(...)`, as app.mjs 268 to 274 does.

### F16 Smell. Dropping the run.mjs flags also drops the DPR pin

Plan lines 206 to 208 and 276.

Evidence: `CHROMIUM_ARGS` (run.mjs 500 to 507) also carries `--force-device-scale-factor=1` and `--disable-lcd-text`. The legacy draw scales by `devicePixelRatio` (ECGViewport.js 133 to 140 and 354 to 366), and the lane geometry follows `offsetWidth` and `offsetHeight` (235 to 237 and 336 to 343).

Fix: keep `--force-device-scale-factor=1` or set `deviceScaleFactor: 1`, and fix the viewport element size in the page, as waveform.mjs 70 does.

### F17 Smell. AC6 attributes the result to a mechanism the run cannot show

Plan line 241 says "Sample count in the drawn trace against the same clamp".

Evidence: without the clamp, the extra word for channel 0 writes `Int16Array(501)[501]`, which a typed array silently drops. Clamped and unclamped code produce the same draw.

Fix: state the measured behaviour only ("extra word ignored, no refusal"), and keep the clamp as a source note.

### F18 Nitpick. Line citations are off

- waveform.mjs builder is at 36 to 50, not 42 to 49.
- The refusals builder is at 31 to 57 and its cases at 70 to 79: R4 is line 71, R5 is 72 and R6 is 73, not 72, 73 and 74.
- The distinct UID is at refusals line 33, not 39.
- The legacy visible filter is `getVisibleECGChannelsByFlag`, ECGUtilities.js 82 to 84, not line 77.

Fix: correct each one.

### F19 Nitpick. AC1's showcase half cites a test with other record bytes

Plan lines 228 to 231 cite waveform-geometry.mjs 36 to 39. That file has its own builder (39 to 50, UID `2.25.265903`), so it does not consume R1's bytes.

Fix: cite the same-bytes assertion at waveform.mjs 120, `(lane + .6) * h`.

### F20 Nitpick. The Tier C row reads as a cross-viewer equality claim

Plan line 361 says "both viewers draw identically there", which conflicts with item 4 at plan line 88.

Fix: say "each viewer draws as it does on a GPU host".

## Verified as stated

- HLD and LLD citations: A-spike-gates.md 28, B-parity-surface.md 20 and 24, DEVIATIONS.md 24 and 28, public-api.md 401 to 402, feature-availability.md 223 to 231, use.html 1006 and 1009 to 1011.
- Repository citations: allocation.json 6374 to 6388, page.html 6149, ocelli-dicom waveform.rs 91 and 576, build-page.mjs 49, 177 to 180 and 215, server.mjs 56, run.mjs 345 to 357, package.json `$pins` "NEVER LOADED", `@cornerstonejs/metadata` pinned at 5.8.2.
- Ignore rules: `tools/oracle/out` and `page/dist` are gitignored (.gitignore 51 and 34).
- Cornerstone calibration: the CALIBRATION chain reaches `ecgCalibrationProvider` before `calibrationModuleProvider` (priority 4000 against 0), so AC2's `physicalDeltaY = 0.001` and `physicalDeltaX = 1/500` hold (ecgFromInstance.js 201 to 202).
- ECG_NEXT `getImageData`: dims `[501, 65536, 3]` with `scalarData = new Int16Array(0)` (GenericViewport/ECG/ECGViewport.js 196 to 203).
- AC1 plateau: 500 / 1250 = 0.4, matching the showcase's `laneTop + .6h`.
- No bench subject or benchmarks row mentions ECG.
- F-285 is not absorbed.
- Three tier rows are present, and no new deviation is needed.

## Counts

Defects 11, Smells 6, Nitpicks 3

## Verdict

Not ready for approval, and the plan stays draft. The plan's chosen load path reaches `ecgFromInstance.js`, but eight rows are derived from the orphaned `ECGHelpers.js`. Five expected values are wrong by the cited formulas or the record bytes (AC1 labels, AC3 height, AC5 channels, AC7 module, AC8 warning). Three rows cannot reject the wrong behaviour they name (AC4, AC10, AC3's sensitivity). The builder export as written would run the browser tests on import.
