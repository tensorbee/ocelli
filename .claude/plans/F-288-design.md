# F-288, Measured cornerstone comparison of ECG waveform viewing in the showcase

**Status**: approved
**Epic ref**: E38.74
**Sprint**: S49
**Estimate**: 1w

## Normative source, transcribed

The HLD is thin on viewer features and thinner on ECG. What it has, quoted.

Spike gate A5, `docs/hld/A-spike-gates.md` line 28:

> | A5 | Are WSI and ECG viewports in scope? | Marked DEFER in the parity checklist. A product decision that moves the Phase 1 total |

Parity surface, `docs/hld/B-parity-surface.md` line 24:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |

The same file's line 20 says "Measured from cornerstone3D
v5.8.9 source." Deviation D-11 corrects the version:

> The oracle pins `@cornerstonejs/core`, `@cornerstonejs/tools` and `@cornerstonejs/dicom-image-loader` at exactly `5.8.2`

(`docs/hld/DEVIATIONS.md` line 28. v5.8.9 does not exist. The pinned tree is
at `tools/oracle/node_modules/@cornerstonejs/` and that is the measured
reference for this story.)

Tier rule, `docs/hld/DEVIATIONS.md` line 24:

> A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer

The waveform feature's own LLD declarations. `docs/lld/public-api.md` lines
401 to 402:

> F-265 adds `packages/core/src/waveform.ts`, exported from `@ocelli/core`. `WAVEFORM_MAX_SAMPLES` is 4194304.

`docs/lld/feature-availability.md` lines 223 to 225:

> The F-265 waveform route declares the same answer in every tier. The local route reads and calibrates in the native process and draws on the page's 2D canvas.

and lines 226 to 231:

> Neither path resolves an adapter, requests a GPU device or runs a compute shader, so ECG display is available on tier A, tier B and tier C alike, and the GPU-less CI browser job draws the same traces as an equipped host. A waveform that the reader refuses is a named `waveform-` refusal, not a tier answer.

The product contract the user docs state. `examples/folder-viewer/src/use.html`
line 1006:

> One recording means one group: the Waveform Sequence must hold exactly one multiplex group item, and zero or more than one refuses `waveform-groups`.

and lines 1009 to 1011 name `waveform-class`, `waveform-groups` and
`waveform-interpretation` as refusals.

The carried acceptance. `.claude/plans/F-265-design.md` line 1558, AC26,
demands "the measured cornerstone comparison, including that cornerstone
draws the first group raw with a fixed 0.001 calibration module and truncates
silently", names "the fake volume `getImageData`" as below the floor, and
rejects "a claim of all waveform formats, of multiple groups, of calibration
parity with the reference, a sweepSpeed behaviour claim, a waveform timing
claim, or an unlisted below-floor item". The operator carried AC26 to this
story on 2026-11-23 (`docs/sprints/allocation.json` lines 6385 to 6388 and
`.claude/scratch/S49-design-extracts/F-288-from-F-265.md` lines 34 to 36).

The HLD states no ECG draw formula, no waveform comparison procedure and no
record layout for this comparison. Where this plan needs such a rule it is a
plan decision, listed below.

## What the specification does not cover

Every item here is this plan's decision, not a specification:

1. The comparison harness. The HLD names no procedure for measuring a
   cornerstone behaviour against the showcase. This plan builds one as an
   oracle-harness page and driver (Approach).
2. Which cornerstone entry point is measured. The pinned tree has two ECG
   viewport classes (`RenderingEngine/ECGViewport.js` and
   `RenderingEngine/GenericViewport/ECG/ECGViewport.js`, selected by
   `ViewportType.ECG` and `ViewportType.ECG_NEXT` at
   `enums/ViewportType.js` lines 13 to 14 and
   `RenderingEngine/helpers/viewportTypeToViewportClass.js` lines 50 to 51
   and 82 to 85). The plan measures the legacy ECG viewport as the primary
   entry and adds one ECG_NEXT confirmation record, because the More row's
   below-floor claim "the fake volume `getImageData`" is written against
   `getImageData` bodies in both classes.
3. Where the measurement output lives. The plan chooses the gitignored
   oracle output directory for the raw JSON and this plan file plus the More
   row for the durable statements.
4. How the two viewers' canvases are compared. They have different lane
   layouts, so no pixel equality is possible. The plan compares named
   per-record observables, each hand-computed from the cited source before
   it is measured.
5. How the same record bytes reach both sides. The plan moves the record
   builders and the refusal case list out of the two F-265 browser test
   files into one new side-effect-free module that both the tests and the
   oracle driver import, not by duplicating them. Exporting from the test
   files in place is not available: both end in an unconditional
   `main().catch(...)` (`waveform.mjs` line 1072,
   `waveform-refusals.mjs` line 156), `main` throws at once without
   `F265_VIEWER_BINARY` (`waveform.mjs` lines 56 to 57, refusals 68 to 69),
   and both top-level-await their imports (`waveform.mjs` lines 12 to 14,
   refusals 12 to 13), so importing either file would run a browser test.
6. No timing. `tools/bench/subjects.json` has no ECG subject (grep returned
   nothing) and `docs/lld/benchmarks.md` has no waveform row. F-285's first
   draw benchmark is separate by the allocation note.

## Problem and reproducer

The More row, `examples/folder-viewer/src/more.html` line 162, ends with:
"The measured cornerstone comparison for this feature is pending, and the
fake volume getImageData still sits below the floor." Its cornerstone
sentences ("draws only the first group of a multi-group instance, raw with a
fixed 0.001 calibration module, and truncates the rest silently") rest on
source reading with citations but on no executed measurement. The allocation
note requires the story to "Measure cornerstone3D 5.8.2's ECG viewport on the
F-265 synthetic records against the showcase and record the named
differences" (`docs/sprints/allocation.json` line 6385). On top of that
carried requirement, this plan adds its own rule: a named difference with no
measurement is not acceptance.

Reproducer. Each named claim is checkable today from source and becomes
measured this way. The driver of Approach builds the F-265 synthetic records
in a temporary directory, passes their bytes to a headless Chromium page
running the pinned 5.8.2 packages, drives the ECG viewport per record, reads
back the drawn canvas, and writes one JSON observation per record. The
measured load path is `setEcg(imageId)` into `loadECGWaveform`
(`ECGUtilities.js` lines 13 to 49), whose `metaData.get` calls resolve
through `@cornerstonejs/metadata`: the instance lookup and ecg tag module
providers (`tagModules.js` lines 19 and 24 to 49), then
`ecgFromInstanceProvider` at priority 4000 (`ecgFromInstance.js` lines 180
to 189) building the module from the naturalised instance
(`ecgFromInstance.js` lines 103 to 179). Every expected value below is
derived from that path. The same
records run through the existing showcase browser tests, whose recorded
assertions are the showcase half of every row. Expected observations are
named per acceptance row below. Current behaviour: no harness exists, the
row says pending. Source identity: the pinned 5.8.2 packages under
`tools/oracle/node_modules` (D-11).

## Scope, API and compatibility

In scope:

- A new oracle-harness ECG page (`tools/oracle/page/ecg.html` and
  `tools/oracle/page/ecg.mjs`) and a new record-driven driver
  (`tools/oracle/src/ecg.mjs`), both implementation-time files. The page
  exposes `window.__oracleEcg` with the same `ready()` plus per-record call
  shape the existing pages use (`tools/oracle/page/app.mjs` lines 4 to 5).
  Both viewport classes the More row names are measured: the legacy
  `ViewportType.ECG` pass over every record and one `ViewportType.ECG_NEXT`
  pass over R1 (AC11).
- `tools/oracle/build-page.mjs` gains the page in `PAGE_HTML` (line 49) and
  `entryPoints` (lines 177 to 180).
- The record builders and the refusal case list move from the two browser
  test files into a new side-effect-free module,
  `examples/folder-viewer/tests/browser/waveform-records.mjs`, imported by
  both test files and by the driver. The builders' bodies move without
  changing, and no assertion in the tests changes. The module also exports
  the element helpers the builders use (`u16`, `u32`, `el`, `sequence`,
  `waveform-refusals.mjs` lines 15 to 28) and re-exports `longEl`, which the
  builders import from `tools/bench/src/viewer_work.mjs` (exported at line
  198, used at `waveform-refusals.mjs` lines 34 and 52). From these the
  driver records R0 unchanged as the comparison base and builds the two
  cornerstone-only records R3b and R11 with the composer that reproduces R0
  byte for byte, each with only its own option added, so no existing case's
  bytes change.
- The comparison table in this plan filled with measured values, and the
  More F-265 row's pending sentence replaced by the measured sentences,
  each naming the viewport class it was measured on.
- User documentation: no change to `README.md` or `use.html`. The comparison
  is a statement about the reference, not a viewer control, and `use.html`
  section 15 already states the showcase's own behaviour.

Explicit non-goals:

- No production viewer code changes. No crate, no `packages/core`, no
  `page.html` or `waveform.rs` edit. The showcase half of every row comes
  from the existing browser tests.
- No bench subject, no timing measurement, no first-draw number. F-285 owns
  that. `tools/bench/subjects.json` stays untouched.
- No `@cornerstonejs/tools` load. The oracle's pin note says tools "is NEVER
  LOADED by this harness" (`tools/oracle/package.json` `$pins`), so the
  reference caliper tool is out of scope and the calibration comparison uses
  the CALIBRATION metadata module and drawn geometry instead.
- No change to any pinned version. D-11 stands.
- No configured-loading measurement (the More row's reference column already
  says "Configured loading not measured").
- No attempt to change cornerstone's behaviour. Differences are recorded,
  not repaired.
- No measurement path through `ECGHelpers.js`
  (`dicom-image-loader`
  `dist/esm/imageLoader/wadors/metaData/ECGHelpers.js`). Nothing in the
  pinned 5.8.2 packages imports it (a grep for `ECGHelpers` and
  `getECGModule` over `tools/oracle/node_modules/@cornerstonejs/` finds
  only the file's own definitions), so it is out of scope and no row cites
  it.

Public signatures: none. This story adds no exported function or type to any
shipped package. The only new callable is the harness page's
`window.__oracleEcg.render(record)`, a test surface with the same standing as
`window.__oracle`.

Compatibility: the builders move into the new module and the two test files
gain an import of it, so the tests' own behaviour is unchanged. The page
build gains one bundle in a gitignored dist tree.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `tools/oracle/page/ecg.mjs` per record | `naturalizePart10Buffer` and the NATURALIZED add path (`@cornerstonejs/metadata` `dist/esm/metaData.js` lines 100 to 102, `utilities/metadataProvider/naturalizedHandlers.js` lines 46 to 56 and 30) | The driver passes one Part 10 record's bytes and a distinct image id per record | The naturalised instance the ECG module provider reads |
| The page's ECG module and CALIBRATION queries | `ecgFromInstanceProvider` and `ecgCalibrationProvider` (`@cornerstonejs/metadata` `dist/esm/utilities/metadataProvider/ecgFromInstance.js` lines 103 to 117 and 192 to 216) | Registered when the page's `ready()` calls `coreInit()` and then `dicomImageLoader.init(...)`, which calls `registerLoaders` and so `registerDefaultProviders` and `registerEcgFromInstanceProvider` (`wadors/register.js` line 12, `wadouri/register.js` line 17, `registerDefaultProviders.js` line 33), as `app.mjs` lines 268 to 274 do. Priority 4000 (`ecgFromInstance.js` lines 180 and 221 to 227) | Module values the page records per record |
| The page's waveform load | `DefaultECGDataProvider.load` to `loadECGWaveform` (`core` `dist/esm/RenderingEngine/GenericViewport/ECG/DefaultECGDataProvider.js` lines 5 to 12, `core` `dist/esm/utilities/ECGUtilities.js` lines 13 to 49) | Core's `metaData` delegates to `@cornerstonejs/metadata` (`core` `dist/esm/metaData.js` lines 1 to 3) | Channel arrays, min and max, calibration |
| The page's draw | `ECGViewport.setEcg` then `renderFrame` (`core` `dist/esm/RenderingEngine/ECGViewport.js` lines 176 to 195 and the `drawECGTraces` call at lines 380 to 387) | `ViewportType.ECG` resolves to the legacy class (`viewportTypeToViewportClass.js` lines 50 to 51), and the page leaves `config.rendering.useGenericViewport` unset so `getUseGenericViewport()` is false (`init.js` lines 164 to 166) and no remap runs (`BaseRenderingEngine.js` lines 179 to 209) | The drawn canvas, read back as bytes |
| The page's ECG_NEXT pass over R1 | `setDisplaySets({ displaySetId: imageId })` (`GenericViewport/ECG/ECGViewport.js` lines 42 to 63) through `DefaultECGDataProvider.load` to `loadECGWaveform` (`DefaultECGDataProvider.js` lines 4 to 12), the id falling back to itself (`genericViewportDisplaySetAccess.js` lines 51 to 63) | One extra viewport of type `ViewportType.ECG_NEXT`, and the page records the constructed class or `viewport.type` so a remap to `ECGViewportLegacyAdapter` (`viewportTypeToViewportClass.js` lines 82 to 86) cannot pass silently | The drawn canvas and the direct `getImageData` read |
| The driver's records | The builders of the new shared module `tests/browser/waveform-records.mjs`, R0 recorded unchanged as the comparison base, plus R3b and R11 built by the composer that reproduces R0 byte for byte, with only each record's own option added, from the module's exported element helpers, the composer asserted byte-equal to R0 with no variation | Same bytes both sides, one temporary directory per run | Record files and their JSON expectations |
| `more.html`'s F-265 row | This plan's filled comparison table | `/implement-feature` section 7 edits the row text | The row's measured sentences |

Unchanged consumers: the F-265 waveform browser tests' behaviour, whose
files now import the moved builders, and the Rust waveform tests are
unaffected. The page's real draw path
(`page.html` line 6149 calls `core.drawWaveform`) is untouched.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Page, no record | `render({ id, base64 })` for one record | The instance is naturalised under that id, the viewport loads and draws, the canvas is read back, one JSON observation is returned | A load throw is caught and returned as `outcome: "refused"` with the message class, no canvas readback for that record |
| Page, previous record drawn | `render` for the next record | The engine is cleared and rebuilt per record: the legacy pass resets through `setEcg`'s `clearDisplaySets()` (`RenderingEngine/ECGViewport.js` line 177), the ECG_NEXT pass through `setDisplaySets`, which calls `removeAllData` first (`GenericViewport/ECG/ECGViewport.js` lines 42 to 43) | A refused record leaves no draw behind and is never reported against the next record's canvas |
| Metadata registry | Records with distinct image ids | Each record's instance is reachable only under its own id, the driver gives each record a distinct image id and asserts it, and the metadata store keys by image id, so R3b and R11 sharing R0's SOP Instance UID (both built at index 0, `waveform-refusals.mjs` line 33) do not alias | A duplicate id across records would alias two instances, so the driver asserts id uniqueness before the run |

The harness is otherwise stateless: nothing is cached between runs, the page
is reloaded by the driver per run, and the invariants that span consumers
are that both sides of a row consume the same record bytes and that every
row after AC1 is reported only from a run in which AC1 passed first.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Temporary record directory | The driver, one `mkdtemp` per run, the pattern of `waveform.mjs` lines 60 to 63 | Run-local path | Records written and byte-length checked before the browser starts | The driver removes the directory in a `finally` block, the same discipline as `waveform.mjs` line 94 and its `finally` removals at lines 1056 to 1057 |
| Comparison JSON | The driver, written to `tools/oracle/out/ecg-comparison.json`, inside the gitignored `tools/oracle/out` | Named by run date, the pin and the page's `ready()` init console output in header fields | The driver exits non-zero unless every record produced an observation | A rerun overwrites the file whole, the run is deterministic, no randomness enters the records |
| Built page bundle | `npm run build:page` in `tools/oracle`, into the gitignored `page/dist` | Content of the pinned sources at build time | `build-page.mjs` prints its built page count (line 215) | Rebuild is idempotent |
| The durable statements | This plan's filled table, the `more.html` F-265 row and the matching section of `docs/lld/oracle.md` | Tracked files, each naming the cornerstone pin 5.8.2, the record set R0 to R10 plus R3b and R11, and the driver command `node tools/oracle/src/ecg.mjs` that regenerates the JSON | The implementation commit | A measured number contradicted by a rerun stops the story and reopens the row, the plan is not edited around a failed rerun |

There is no browser or device setter to recover: the page requests no GPU
context (the ECG viewport takes a 2d context, `GenericViewport/ECG/ECGViewport.js`
line 22) and the harness runs on ordinary headless Chromium without the
SwiftShader flags `run.mjs` needs for WebGL (`tools/oracle/run.mjs` lines 502
to 503), because no frame here goes through WebGL. The device-scale pin that
same list carries (line 504) is kept, per Approach step 3.

## Numbered acceptance inventory

The records. R0 is the refusal builder's own base record, `waveform(0,
'Base', {})` with no case options (`waveform-refusals.mjs` lines 31 to 57),
the comparison base for AC6 and AC10. R1 and R2 are `waveform(false)` and
`waveform(true)` of
`tests/browser/waveform.mjs` lines 36 to 50: three channels I, II, III, 501
samples per channel at 500 Hz, 16-bit SS, R1 with sensitivity 0.001 mV,
correction 1, baseline 0 and stored 0 at sample 0, 500 in the middle and
1000 at sample 500, R2 with sensitivity 0.002, baseline -1.5 and stored 1000
at sample 0 and 0 elsewhere. R3 to R10 are the cases of
`tests/browser/waveform-refusals.mjs` lines 70 to 79: R3 two groups (line
74), R4 truncated samples, two bytes short (line 71), R5 extra samples, two
bytes over (line 72), R6 zero groups (line 73), R7 unsupported sample width,
32 bits (line 78), R8 respiratory class
`1.2.840.10008.5.1.4.1.1.9.6.1` (line 76), R9 the General 32-bit class
`1.2.840.10008.5.1.4.1.1.9.1.4` (line 77), R10 both skew forms, (003A,0214)
and (003A,0215) both present as `'0'` (line 75). Two further records are
cornerstone-side only and are never run through the showcase: R3b, two
groups whose group items differ (a different final sample in group two),
built because the R3 builder repeats one identical group buffer
(`waveform-refusals.mjs` line 56), and R11, a single group with a nonzero
Channel Time Skew, (003A,0214) = `'0.1'` seconds, which is 50 samples at
500 Hz, carried by every channel item, built because R10 writes both skew
forms as `'0'` (`waveform-refusals.mjs` line 40). R11 is built by the
composer that reproduces R0 byte for byte, with only the time skew option
added, and R3b from the shared module's exported element helpers, so no
existing case's bytes change.

The showcase half of every row is the recorded behaviour of the existing
browser tests on these same records: the R1 plateau expectation asserted by
the pixel read at `waveform.mjs` line 120, where the sampled row sits at
`(lane + .6) * h` of a three-lane canvas (the same 0.4-of-lane fact as the
"laneTop + .6h" comment at `waveform.mjs` lines 42 to 45) and the refusal
codes of `waveform-refusals.mjs` lines 70 to 79, which `use.html` lines 1009
to 1011 document. For AC2 and AC3 the showcase half is the R2 caliper and
baseline record: `waveform.mjs` lines 231 to 237 assert the caliper reads
`'1 s, 2 mV'` from stored 1000 at sensitivity 0.002 over baseline -1.5, and
lines 252 to 253 place the baseline from minimum -1.5 over range 2.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | R1 through the legacy ECG viewport draws three lanes and a full-duration trace in each, and the stored-500 plateau of each raw lane sits 0.4 of the lane height above that lane's baseline, the same fraction the showcase's calibrated lane shows for the same record. The legacy class names the lanes "Channel 1", "Channel 2" and "Channel 3", not I, II, III: the builders write the names as Channel Label (003A,0203) (`waveform.mjs` line 38, `waveform-refusals.mjs` line 37) and write no Channel Source Sequence, so `buildEcgModuleFromInstance` yields an empty `codeMeaning` (`ecgFromInstance.js` lines 117 to 119) and `loadECGWaveform` falls back to `` `Channel ${index + 1}` `` (`ECGUtilities.js` lines 24 to 26) | The driver's pixel scan of the read-back canvas against the hand-computed layout from `computeChannelScale` (`ECGViewport.js` lines 224 to 242) and `drawECGTraces` (`ECGUtilities.js` lines 193 to 195), the names read from `viewport.getVisibleChannels()` (`ECGViewport.js` lines 212 to 217) and from a `fillText` capture like the one `waveform.mjs` lines 75 to 81 already use | A harness that reports load success without opening a drawn frame, any pixel-equality comparison of the two viewers' differently laid out canvases, and any claim that the reference draws the labels I, II, III | Implementation, then integrated |
| AC2 | The CALIBRATION module for R1 and for R2 returns the fixed synthesized region with `physicalDeltaY = 0.001` and `physicalDeltaX = 1/500 = 0.002`, while R2's own file calibration is sensitivity 0.002 with baseline -1.5, so the module does not match the file | The driver records `metaData` CALIBRATION values per record (`ecgFromInstance.js` lines 201 to 202 and 212 to 213) against the record's own fields (`waveform.mjs` line 39) | A claim of calibration parity with the reference, which AC26 names as rejected | Implementation, then integrated |
| AC3 | R2 draws raw: the stored-1000 spike reaches 0.8 of the item height above the baseline and the rest of the trace lies on the baseline, with no -1.5 shift applied. The fraction is derived: `computeECGMinMax` starts min and max at 0 (`ECGUtilities.js` lines 50 to 62), so `itemHeight = 1000 * channelScale * 1.25` (line 98), `baseline = yOffset + 0` (line 100) and the spike sits at `baseline - 1000 * channelScale` (line 195), which is 1000 of 1250, that is 0.8 of the lane, not all of it | The pixel scan of R2's lane against that expectation, where `channel.data` is the uncalibrated word array from `convertBuffer` (`ecgFromInstance.js` lines 11 to 34), plus a non-geometric observable that rejects any calibrated value array including a sensitivity-only one: `viewport.getWaveformData().channels[i].max === 1000` and `.data[0] === 1000` for every channel (`ECGViewport.js` lines 218 to 220) | The baseline applied before scaling, the error class F-265's AC3 already named (N1), any calibrated value array, and a claim that the draw honours the file's calibration | Implementation, then integrated |
| AC4 | R3 (two identical groups) loads and draws one group of three lanes with no surfaced refusal, and R3b (two groups whose group items differ, group two at a different plateau) still draws group one's three lanes at plateau 500, so "first group" and not "some one group" is the measured claim (`ecgFromInstance.js` line 108 reads `groups[0]`) | Channel count and lane count from the read-back canvas, the plateau pixel row, and no `outcome: "refused"` entry, against `groups[0]` (`ecgFromInstance.js` line 108) | A claim of multi-group support, a reference that draws the last group or any single group, and a claim that the reference refuses what the showcase refuses as `waveform-groups` | Implementation, then integrated |
| AC5 | R4 (two bytes short) draws with no surfaced refusal, and the missing word is channel III's sample 500, not one per channel: channels I and II keep their final stored 1000, channel III has `data[500] === 0` and max 500, and its lane is half as tall as the other two, because its `itemHeight` halves with the range (`ECGUtilities.js` line 98). The walk is interleaved and the clamp stops it before byte offset 3004, which only channel III's last word reaches (`ecgFromInstance.js` lines 17 and 22, the zero-filled `Int16Array` at line 19), where the showcase refuses `waveform-truncated` | `getWaveformData()` per channel (`ECGViewport.js` lines 218 to 220) for `data[500]` and max, and the lane scan for the half-height third lane. The drawn trace's final x position is not an observable here: the `Int16Array(numberOfSamples)` length is fixed (line 19), so the final x is the same whether or not data is missing (`ECGUtilities.js` line 194) | A named refusal on short data, and a claim of truncation parity | Implementation, then integrated |
| AC6 | R5 (two bytes over) draws 501 samples and ignores the extra word, with no surfaced refusal, where the showcase refuses `waveform-extra`. The measured behaviour is stated only: the extra word is ignored and the draw is unchanged from R1's geometry. The clamp at `ecgFromInstance.js` line 17 is a source note, not an observable: without it the extra word would write past the end of the fixed `Int16Array(501)` (line 19) and be silently dropped, so clamped and unclamped code produce the same draw | The drawn lane scan against R0, the refusal builder called with no case options (`waveform(0, 'Base', {})`, `waveform-refusals.mjs` lines 31 to 57), and `getWaveformData()` channel lengths of 501 (`ECGViewport.js` lines 218 to 220) | Parity of the data-length refusal | Implementation, then integrated |
| AC7 | R6 (zero groups) fails to load and `loadECGWaveform` throws, so the driver records `outcome: "refused"` with the message `[ECG] No ECG waveform data for <id>` (`ECGUtilities.js` lines 15 to 17). The ECG module does not resolve to null: `buildEcgModuleFromInstance` returns null (`ecgFromInstance.js` lines 106 to 107) and the provider then returns `next(...)` (line 188), which is the ecg tag module provider (`tagModules.js` lines 24 to 49 over the nine study and SOP tags of `utilities/modules/ecg.js`), so the module the page records is a non-null object of lower-camel tag values that carries no `waveformData` | The driver's caught error message, and the recorded module object showing it is non-null and lacks `waveformData` | Silence on an empty Waveform Sequence, and a claim that the two viewers refuse for the same reason. Both refuse, with different mechanisms and messages | Implementation, then integrated |
| AC8 | R7 (32-bit words) produces no refusal and no trace, and the named difference is a silent empty draw: `convertBuffer` returns `[]` for the unsupported form as a bare `return []` with no warning (`ecgFromInstance.js` line 33), `loadECGWaveform` substitutes an empty `Int16Array(0)` per channel (`ECGUtilities.js` line 27), and the visible-channel filter drops every channel whose data is empty (`ECGUtilities.js` lines 82 to 84), where the showcase refuses `waveform-interpretation` | The driver expects no warning, no throw, every `channel.data.length === 0` in `getWaveformData()` (`ECGViewport.js` lines 218 to 220) and an empty lane scan of the canvas. The console capture is scoped to the R7 render call, from the start of the render call to a settle round trip after the canvas readback, and expected empty there, so a message the render defers is still this record's when it is emitted before the record's settle wait completes. The driver's Playwright listener attributes every console and pageerror message emitted after the ready window and before the last record's settle wait completes to exactly one record and fails the run otherwise, and AC8 requires R7's listener messages to be empty as well. A message deferred past a record's settle wait is outside what this check observes. The page records its `ready()` init console output separately as a header field, because `coreInit()` always writes one `console.log` (`core` `dist/esm/init.js` lines 72, 76 and 78). A warning inside the render-scoped capture means the run is on a path other than the one cited | A claim that unsupported sample forms refuse by name, and a claim that all waveform formats draw | Implementation, then integrated |
| AC9 | R8 and R9 (storage classes outside the five admitted ones) load and draw through the `setEcg` entry with no storage-class check on that path, where the showcase refuses `waveform-class` for both. The claim is scoped to the entry: no (0008,0016) read exists in `buildEcgModuleFromInstance` (`ecgFromInstance.js` lines 103 to 179). The check lives in the display-set layer this entry bypasses: `isEcgInstance` admits exactly five classes (`metadata` `dist/esm/displayset/isEcgInstance.js` lines 1 to 9) | Successful load and a drawn lane scan per record, plus the recorded observation `isEcgInstance(naturalized)`, expected `false` for both R8 and R9, which locates the class check off the measured path | A parity claim for the five admitted classes, which AC26 names as rejected | Implementation, then integrated |
| AC10 | R10 (both skew forms, (003A,0214) and (003A,0215) as `'0'`) draws exactly like R0, the refusal builder called with no case options, because neither skew tag is read on the measured path (`buildEcgModuleFromInstance` and the provider chain, `ecgFromInstance.js` lines 103 to 189, carry neither tag), where the showcase refuses `waveform-skew` when both are present. R11 (built by the composer that reproduces R0 byte for byte, with only a nonzero Channel Time Skew added, (003A,0214) = `'0.1'` seconds, which is 50 samples at 500 Hz, on every channel item) also draws unchanged, so a reference that honours a nonzero skew is actually excluded and the equality is not vacuous | The R10 and R11 canvas observations equal to R0's, from the same builder's bytes | Any claim that channel skews reach the reference draw, in either direction, and a base record from a different builder, which would not isolate the skew | Implementation, then integrated |
| AC11 | R1 through `ViewportType.ECG_NEXT` draws the same three lanes through `CanvasECGRenderPath`, and `getImageData` on it reports dimensions `[501, 65536, 3]` with `scalarData` an empty `Int16Array(0)`. The pass loads through `setDisplaySets({ displaySetId: imageId })` (`GenericViewport/ECG/ECGViewport.js` lines 42 to 63), whose id falls back to itself (`genericViewportDisplaySetAccess.js` lines 51 to 63). The page leaves `config.rendering.useGenericViewport` unset (`init.js` lines 164 to 166), so requesting `ECG` under a generic remap would construct `ECGViewportLegacyAdapter` instead (`BaseRenderingEngine.js` lines 179 to 209, `viewportTypeToViewportClass.js` lines 82 to 86) | The driver's second viewport pass over R1, the constructed class or `viewport.type` recorded per pass so a remap cannot pass silently, and the direct `getImageData` read (`GenericViewport/ECG/ECGViewport.js` lines 196 to 227), with the legacy body for contrast (`RenderingEngine/ECGViewport.js` lines 391 to 425, which has no `scalarData` field) | The fake-volume claim resting on an unmeasured viewport, any volume read-back claim against an image data object with no samples, and a remapped legacy pass reported as the ECG_NEXT class | Implementation, then integrated |
| AC12 | `tools/oracle/out/ecg-comparison.json` holds one entry per record, R0 to R10 plus R3b and R11, thirteen records, with R1's entry carrying both its legacy pass and its ECG_NEXT pass, each named difference carrying its measured number, its record id and the pin, and no entry carrying an unmeasured claim | The driver's exit status plus a read of the JSON against this table | A named difference carried without its measured number, rejected by this plan's own rule in "Problem and reproducer" | Implementation |
| AC13 | The `more.html` F-265 row no longer says the comparison is pending and states, as measured, each sentence naming the viewport class it was measured on: first group only, raw draw, fixed 0.001 calibration module, silent truncation, no sample-form refusal, silent empty draw for the unsupported sample form, no storage-class check on the `setEcg` entry, Channel Label (003A,0203) unread so the legacy lanes are named Channel 1 to 3, skews unread, and the fake volume `getImageData` below the floor | A manual read of `more.html` line 162 against the filled table, recorded in the story's review with the row text and the table it was compared against. No snapshot check compares the row with the table, and none is added | A claim of calibration parity, of sweepSpeed behaviour, of waveform timing, or any unlisted below-floor item, all named rejections of AC26 | Integration and docs |
| AC14 | The showcase half of every row is executable, not textual: every waveform invocation in the viewer-browser gate arm passes unchanged, with `waveform.mjs` and `waveform-refusals.mjs` running on the same builders the driver imports from the moved module and the other seven keeping their own builders unchanged as the regression guard for the move: `waveform-readouts.mjs`, `waveform-decimation.mjs`, `remote-waveform.mjs` at `F265_DPR=1` and `F265_DPR=2`, `waveform-boundary.mjs`, `waveform-geometry.mjs`, `waveform-painters.mjs` and `waveform-lifecycle.mjs` (`bin/ocelli.sh` gate row at line 70 and the invocations at lines 359 to 368) | The existing test files run as they are after the builder move | Row values copied from the More row's prose instead of from executed showcase behaviour, and a builder move that changes a test's behaviour or runs a test on import | Integrated browser |

## Approach

The smallest implementation that turns the carried claims into measurements.

1. Move the record builders. Their bodies and the refusal case list move
   from `tests/browser/waveform.mjs` (lines 36 to 50) and
   `tests/browser/waveform-refusals.mjs` (lines 31 to 57 and 70 to 79) into
   the new side-effect-free module
   `tests/browser/waveform-records.mjs`, which both test files and the
   driver import. The module exports the element helpers too
   (`waveform-refusals.mjs` lines 15 to 28) so the driver can compose R3b
   and R11. No builder body changes and no assertion changes.
2. Build the page. `tools/oracle/page/ecg.html` and `tools/oracle/page/ecg.mjs`
   follow `app.mjs`'s structure: one exposed object, `ready()` once and one
   call per record, structured results instead of thrown console noise.
   `ready()` calls `coreInit()` and then `dicomImageLoader.init(...)`, which
   registers the default providers, as `app.mjs` lines 268 to 274 do. The
   page imports only the pinned packages `@cornerstonejs/core`,
   `@cornerstonejs/metadata` and `@cornerstonejs/dicom-image-loader`, never
   `@cornerstonejs/tools`. Per record it: naturalises the bytes through the
   NATURALIZED add path with a `part10Buffer` option
   (`naturalizedHandlers.js` lines 46 to 56), records the ECG and CALIBRATION
   module values it then resolves, creates a `RenderingEngine`, enables one
   viewport of type `ViewportType.ECG`, drives `setEcg(imageId)`
   (`RenderingEngine/ECGViewport.js` line 176), waits for the rendered event,
   reads the canvas back with the `getImageData` walk of `app.mjs` lines 360
   to 373, and returns the observation. One pass over R1 additionally uses
   `ViewportType.ECG_NEXT` through
   `setDisplaySets({ displaySetId: imageId })` and reads `getImageData`
   directly (AC11).
3. Build the driver. `tools/oracle/src/ecg.mjs` imports the builders from
   the shared module, composes R3b and R11 from the exported helpers, and
   asserts before the run that its composer with no variation returns bytes
   `Buffer.equals` to `waveform(i, title, {})` for the same index and title
   and that R11, built by the same composer with only the time skew
   option, naturalises to R0's dataset except for `ChannelTimeSkew` 0.1 on
   each of the three channel items.
   It writes R0 to R10 plus R3b and R11, thirteen records, into a temporary
   directory, serves
   `page/dist` with `serveDirectory` (`tools/oracle/src/server.mjs` line 56),
   launches Playwright Chromium with the device scale pinned to 1, either
   `deviceScaleFactor: 1` as `waveform.mjs` line 70 sets or
   `--force-device-scale-factor=1` as `run.mjs`'s `CHROMIUM_ARGS` already
   carries (`tools/oracle/run.mjs` line 504), and with the viewport element
   size fixed in the page, because the legacy draw scales by
   `devicePixelRatio` (`ECGViewport.js` lines 133 to 140 and 352 to 366) and
   the lane geometry follows `offsetWidth` and `offsetHeight` (lines 235 to
   237 and 336 to 343). It passes each record as base64 through
   `page.evaluate` and writes the JSON. R1 runs first and is the positive
   control: every other row is reported only from a run in which AC1 passed
   on that same run. Each record's expected values sit beside its
   construction in the driver as hand-computed comments citing the source
   lines, the discipline the showcase tests already use (`waveform.mjs`
   lines 42 to 45).
4. The comparator. Per record and per observable: the cornerstone measured
   value against the hand-computed expectation from the cited lines, and the
   showcase value against the existing tests' recorded assertions, re-run by
   AC14. No pixel comparison crosses the two viewers. A difference is named
   only when both halves are numbers or named codes.
5. Fill the table in this plan from the JSON, then edit the `more.html` F-265
   row. The pending sentence is replaced by the measured sentences, the
   at-the-floor and below-the-floor structure is kept, and AC26's rejected
   claim list stays the gate on the wording.

Rejected alternatives:

- Driving the showcase viewer from the oracle driver. That would duplicate
  the browser tests' startViewer plumbing for no new observable.
- A custom `dataProvider` handed to the ECG viewport constructor
  (`GenericViewport/ECG/ECGViewport.js` line 23 accepts one). Rejected: it
  bypasses the loader, and the loader's conversion, first-group and
  truncation behaviour are exactly what is being measured.
- A pixel-level comparator over both canvases. Rejected under "What the
  specification does not cover" item 4.
- Reusing `run.mjs` as the driver. Its flags, manifest, sidecars and corpus
  guards are corpus-shaped, and an ECG record set is not a corpus row. The
  smaller driver borrows only the server and the read-back pattern.

## Dependencies, write ownership and resources

Declared dependency: F-265, delivered in S48
(`docs/sprints/allocation.json` lines 6374 to 6383). Source-level
dependencies, in safe order:

1. The new shared module `tests/browser/waveform-records.mjs`, the two
   browser test files that now import it, and the driver that imports it.
   These four files cannot have concurrent writers in one story.
2. `tools/oracle/build-page.mjs`, `page/ecg.html`, `page/ecg.mjs`,
   `src/ecg.mjs`. One owner, the page build, no shared shaders and no GPU
   exclusivity.
3. `more.html` line 162 and this plan's table. Written last, from the JSON.

No ledger, no corpus, no wasm module and no benchmark harness is touched.
`tools/oracle/package.json` is touched only if the driver needs a script
entry, and the pinned dependency block does not move (D-11).

## Verification and evidence reuse

Focused checks, in order: the page build (`npm run build:page` in
`tools/oracle`), the driver run (`node tools/oracle/src/ecg.mjs`) over R0 to
R10 plus R3b and R11, thirteen records, reported
only after AC1 passes on the same run, every waveform invocation in the
viewer-browser gate arm unchanged (the AC14 list:
`waveform.mjs`, `waveform-refusals.mjs`, `waveform-readouts.mjs`,
`waveform-decimation.mjs`, `remote-waveform.mjs` at `F265_DPR=1` and
`F265_DPR=2`, `waveform-boundary.mjs`, `waveform-geometry.mjs`,
`waveform-painters.mjs`, `waveform-lifecycle.mjs`), and
`python3 scripts/prose_check.py` over the edited documents. The final
required profile is the sprint gate set the workflow's `/verify` runs
(`.claude/WORKFLOW.md` lines 162 to 174), with no new gate.

Input identities: the record bytes are deterministic functions of the
builders in the shared module plus the driver-composed R3b and R11, and the
JSON header names the pin 5.8.2 and the driver commit. Reference identity:
the pinned packages at
`tools/oracle/node_modules/@cornerstonejs/`, version-asserted as
`run.mjs` does for its own pins (lines 345 to 357).

Evidence reuse: F-265's browser tests are the showcase half and are not
rewritten. F-265's plan rows AC3, AC17 and AC26 stay the wording authority
for the calibration, caliper and row-truth claims (`.claude/plans/F-265-design.md`
lines 1535, 1549 and 1558).

What invalidates evidence: a moved pin, a changed builder, a rerun that
contradicts a recorded number, and a busy-host excuse. No timing is measured
here, so no idle-host prerequisite exists. The host class is ordinary
headless Chromium, the same class the existing browser tests run on, so no
F-216 host-class measurement is deferred.

Baseline and output changes: `tools/oracle/out` is gitignored, so the JSON
changes no tracked baseline. The plan table and the More row are the only
tracked output changes, and their policy is AC12 and AC13.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. Both sides draw inside their own page's 2d canvas and no pixel leaves either
- Render-loop allocation: none. No production render loop is touched. The harness allocates freely outside any shipped frame path
- unsafe: none
- Tier A (WebGPU): full, unchanged. The showcase waveform route already draws on the 2d canvas on every tier (`docs/lld/feature-availability.md` lines 223 to 230) and this story changes no draw path
- Tier B (WebGL2): full, unchanged, same declaration
- Tier C (CPU): full, unchanged, same declaration. The comparison itself runs on CPU-only headless Chromium and each viewer draws there as it does on a GPU host, which is the D-07 answer in action rather than a new one

The story introduces no tier-gated feature, so all three rows carry the
already-declared answer and none is degraded by this work.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Existing browser tests, unchanged | The showcase half of every row on the same record builders, run over the full AC14 gate-arm list | `examples/folder-viewer/tests/browser/waveform.mjs`, `waveform-refusals.mjs`, `waveform-readouts.mjs`, `waveform-decimation.mjs`, `remote-waveform.mjs` at DPR 1 and 2, `waveform-boundary.mjs`, `waveform-geometry.mjs`, `waveform-painters.mjs`, `waveform-lifecycle.mjs`, where `waveform.mjs` and `waveform-refusals.mjs` import `tests/browser/waveform-records.mjs` and the other seven keep their own builders and run unchanged as the regression guard for the move |
| Existing Rust tests, unchanged | The reader half of the showcase's refusals, including `WAVEFORM_MAX_SAMPLES` = 4,194,304 (`crates/ocelli-dicom/src/waveform.rs` line 91, checked at line 576) | `crates/ocelli-dicom/tests/waveform.rs`, `examples/folder-viewer/tests/preview.rs` |
| New harness run | The cornerstone half: thirteen records, R0 to R10 plus R3b and R11, one JSON observation each, every row of the table measured | `tools/oracle/src/ecg.mjs` driving `tools/oracle/page/ecg.mjs`, output `tools/oracle/out/ecg-comparison.json` |
| Manual More row read | The More row's sentences match the filled table. This is a manual read recorded in the story's review with the row text and the table it was compared against. `scripts/prose_check.py` checks prose style only, and no snapshot check compares the row with the table | `more.html` line 162 against this plan |

No new fixture table is needed: there is no pixel or geometry arithmetic in
Rust in this story. The hand-computed expectations live as cited comments in
the driver next to each record, which is the browser-test discipline
(`waveform.mjs` lines 42 to 45), and every number a row states is
measured by AC1 to AC11 before AC12 records it.

## Parity surface covered

The surface's only waveform-adjacent row is "Viewport types | 12" naming "ECG
and \_NEXT variants" (`docs/hld/B-parity-surface.md` line 24). This story
establishes no parity row and removes none: its whole output is a record of
named differences against the reference, which is the opposite of a parity
claim. Spike A5's DEFER note stands. "None" is the covered set.

## Deviations

None. D-11 (the 5.8.2 pin) and D-07 (tier C) are already declared and are
cited as they stand, not extended.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/feature-availability.md`: the F-265 waveform paragraph (lines 223
  to 231) gains the measured cornerstone comparison sentences, replacing the
  pending state the extract records.
- `docs/lld/oracle.md`: one paragraph naming the ECG harness page and driver
  and the record set. Per the lead ruling on the comparison JSON, the
  paragraph names the cornerstone pin 5.8.2, the record set R0 to R10 plus
  R3b and R11, and the command that regenerates the JSON
  (`node tools/oracle/src/ecg.mjs`), since `build-page.mjs` line 49 already
  lists three pages and the ECG page is the fourth.

## User-facing documentation impact

`/implement-feature` section 7 updates:

- `examples/folder-viewer/src/more.html` line 162, the F-265 row: the pending
  sentence replaced by the measured named differences, per AC13.
- `examples/folder-viewer/src/use.html`: no change. Section 15 states the
  showcase's own behaviour, which does not move.
- `README.md`: no change. The waveform paragraphs (line 355 and the histogram
  notes around lines 747 to 750) describe viewer behaviour, not the
  reference.

## Open questions

1. Which viewport class does the More row's "fake volume getImageData" name?
   Both classes have the body (legacy `RenderingEngine/ECGViewport.js` lines
   391 to 423 with no `scalarData` field, ECG_NEXT
   `GenericViewport/ECG/ECGViewport.js` lines 196 to 227 with
   `new Int16Array(0)`). This plan measures both, AC11 covering the ECG_NEXT
   body and AC1 to AC10 the legacy class. If the operator reads the claim as
   one class only, AC11's second pass narrows to it. Affected ACs: AC11.
   Consequence of deferral: none, both are measured. Decision owner: the
   operator, at plan approval.
2. Where the durable comparison JSON belongs if a reviewer wants it tracked
   rather than gitignored. Options: keep `tools/oracle/out/ecg-comparison.json`
   ignored with the plan table as the tracked record (this plan's choice), or
   a tracked file under `tools/oracle/`. Affected ACs: AC12, AC13. Decision
   owner: the operator, at plan approval. Consequence of deferral: the plan
   table stands either way and only the raw JSON's home moves.
3. The exact registry wiring the page uses for the NATURALIZED add path is
   named from source (`metaData.js` lines 100 to 102,
   `naturalizedHandlers.js` lines 46 to 56) but not executed by this design.
   AC1 is the positive control: if R1 does not load through that path, the
   wiring is corrected against the pinned source before any other row is
   recorded. Affected ACs: AC1 and every row after it. Decision owner: the
   implementation, with the positive control as the gate. Consequence of
   deferral: none, the control catches it.

## Lead rulings on the open questions, 2026-11-24

1. **Viewport classes.** Both are measured, as proposed. The More row names
   each claim against the class it was measured on.
2. **Raw comparison JSON.** It stays gitignored under `tools/oracle/out`,
   like the other oracle output. The durable record is this plan's measured
   table and the matching section of `docs/lld/oracle.md`, each naming the
   cornerstone pin, the record set and the command that regenerates the
   JSON.
3. **AC1 as the positive control.** Accepted. Every later row is reported
   only after AC1 passes on the same run.

## Lead rulings for design pass 1, 2026-11-24

`.claude/reviews/F-288-design-pass-1.md` found that the measured load path
reaches `@cornerstonejs/metadata`'s `ecgFromInstance.js`, not the loader's
`ECGHelpers.js`. Every expected value is re-derived from the code the path
actually runs. These rulings settle the choices it leaves open.

- **Distinct variants (F8, F9).** A two-group record whose groups differ,
  and a record with a nonzero skew, are added for the cornerstone side only,
  so "first group" and "skew applied" are each observable. The showcase's
  existing refusal of those records is unchanged.
- **More row check (F11).** AC13 is a manual read, recorded in the story's
  review with the row text and the table it was compared against. No new
  snapshot check is added.
- **Shared builders (F1).** The record builders and the refusal case list
  move into a new side-effect-free module that both browser tests and the
  oracle driver import, and that module is in the write set.

## Lead rulings for design pass 2, 2026-11-24

From `.claude/reviews/F-288-design-pass-2.md`, carried into the body and
the acceptance inventory. The base record is R0, `waveform(0, 'Base', {})`,
so the set is thirteen records. R11 is built by the composer that
reproduces R0 byte for byte, with only the time skew option added, and the
driver asserts the composer with no variation is byte-equal to R0.

## Measured comparison, 2026-11-24

Filled from the run that `node tools/oracle/src/ecg.mjs` printed into
`tools/oracle/out/ecg-comparison.json` on 2026-11-24, against the pinned
5.8.2 packages, on headless Chromium at device pixel ratio 1 with both
viewports at 600 by 600 device pixels. The composer with no variation was
byte-equal to `waveform(0, 'Base', {})` at 3854 bytes, and R11's
naturalised dataset differed from R0's on exactly the three
`ChannelDefinitionSequence[i].ChannelTimeSkew` paths, undefined to 0.1. The
run passed the positive control first and then all twenty-five checks,
grouped under the eleven rows below. The showcase half of every row is the
existing browser test
suite, which passed unchanged the same day.

| Row | Record | Viewport class | Measured | Named difference against the showcase |
|----|--------|----------------|----------|----------------------------------------|
| AC1 | R1 | ECG (legacy) | Three lanes at recorded ecgWidth 151, ecgHeight 151, channelScale 0.0362667, ratio 3.97351. Baseline stroke bands begin at rows 196, 396 and 596, the stored-500 plateau bands at 126 to 129, 326 to 329 and 526 to 529, and the plateau's first white column is 0 against the hand-derived 0. The trace's last white column is 598 in each of the three plateau bands against the expected x of sample 500, 598.8, and the drawn label band centres are 29, 229 and 429. The plateau fraction measured 0.4 against the item height 180.1 read from the drawn label. The drawn and visible channel names are Channel 1, Channel 2, Channel 3, and the ECG module's channel code meanings are all empty | The showcase names the lanes I, II and III from Channel Label and the calibrated plateau reads at the same 0.4 fraction from the file's own sensitivity |
| AC2 | R1 and R2 | both | CALIBRATION physicalDeltaY 0.001, physicalDeltaX 0.002, regionLocationMaxX1 501, regionLocationMaxY1 65535, referencePixelY0 32768, identical for R1 (sensitivity 0.001, baseline 0) and R2 (sensitivity 0.002, baseline -1.5) | The module is fixed and ignores the file's own calibration, which the showcase reads |
| AC3 | R2 | ECG (legacy) | The value array is raw: first 1000, mid 0, min 0, max 1000, length 501 per channel. The topmost sparse-white row of each lane measures 56, 256 and 456 against the expected spike tops 55.89, 255.89 and 455.89, 0.8 of the item height above each baseline, and no plateau band exists | The showcase applies sensitivity 0.002 and baseline -1.5 and the caliper reads 1 s, 2 mV from the same record |
| AC4 | R3 and R3b | ECG (legacy) | Both draw the standard three lanes at the R0 rows with the plateau's first column at 0, and no refusal. R3b's groups differ (group two's final sample is 250), so the drawn plateau is group one's | The showcase refuses both records as waveform-groups |
| AC5 | R4 | ECG (legacy) | Channels I and II keep max 1000 and data[500] 1000, channel III has max 500 and data[500] 0, all lengths 501. The third item height halves (measured bands at 241, 441 and 551 for the baselines and 173, 373 and 483 for the plateaus) | The showcase refuses waveform-truncated. The missing word is the last word of channel III only |
| AC6 | R5 | ECG (legacy) | Channel lengths 501 and the draw matches R0's rows, no refusal | The showcase refuses waveform-extra |
| AC7 | R6 | ECG (legacy) | outcome refused with the message `[ECG] No ECG waveform data for ecg-oracle:R6`. The recorded module is non-null, carries no waveformData, and its keys are the lower-camel tag values modality, seriesDescription and sopClassUID | The showcase refuses waveform-groups by name. Both refuse, with different mechanisms |
| AC8 | R7 | ECG (legacy) | outcome drawn, every channel data length 0, an empty lane scan, and a render-scoped console capture of zero messages | The showcase refuses waveform-interpretation by name. The reference draws nothing and says nothing |
| AC9 | R8 and R9 | ECG (legacy) | Both draw the standard rows, and `isEcgInstance` is false for both | The showcase refuses waveform-class for both. The storage-class check sits off the measured `setEcg` path |
| AC10 | R10 and R11 | ECG (legacy) | Both draw the row bands of R0 and the plateau's first white column at 0, the hand-derived column with the skew ignored, so a horizontal shift is excluded and not only a vertical one. R11 carries a nonzero Channel Time Skew of 0.1 s, 50 samples at 500 Hz, on every channel item | The showcase refuses waveform-skew when both skew forms are present. Neither skew tag reaches the reference draw |
| AC11 | R1 | ECG_NEXT | The constructed viewport type is ecgNext through `setDisplaySets`, with the legacy pass's type ecg, both asserted against the enum values. The same three lanes at the standard rows. `getImageData` reports dimensions [501, 65536, 3] with `scalarData` an empty Int16Array, and the legacy `getImageData` has no scalarData field at all | The fake volume getImageData carries no samples on either class and sits below the floor |
