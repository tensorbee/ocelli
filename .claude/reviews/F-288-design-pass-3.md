# F-288 design review, pass 3

- File: `.claude/plans/F-288-design.md` (566 lines, read whole)
- sha256: `64b289086da7e9300c06572ad6fc3b87baf27ed91b9faf6a2aa63d2c06e73241` (shasum -a 256)
- Prior pass: `.claude/reviews/F-288-design-pass-2.md` (read whole, 4 defects, 2 smells, 1 nit)
- Fix round text: `git diff HEAD -- .claude/plans/F-288-design.md` (54 insertions, 28 deletions)
- Branch: sprint/s49, read only. No repository file was edited and nothing was built.
- Reference: `tools/oracle/node_modules/@cornerstonejs/metadata` 5.8.2 and core 5.8.2
- Judged against CLAUDE.md and every lead ruling at plan lines 531 to 566 (binding)

## How the changed values were checked

`waveform-refusals.mjs` lines 15 to 57 were extracted with sed into `builders.mjs` in this directory, not retyped, with `longEl` and `shortEl` imported from `tools/bench/src/viewer_work.mjs`. A composer was derived from the same lines by sed, renaming `waveform` to `compose` and adding one option that appends `el(0x3a, 0x214, 'DS', options.timeSkew)` to each channel item. `run.mjs` then ran under Node against the pinned `@cornerstonejs/metadata` after `registerDefaultProviders()`, through `metaData.addMetaData(NATURALIZED, id, { part10Buffer })` and `metaData.get` of NATURALIZED, ECG and CALIBRATION.

| Check | Observed |
|-------|----------|
| `compose(0, 'Base', {})` against `waveform(0, 'Base', {})` | `Buffer.equals` true, 3854 bytes |
| R0 module | 3 channels, 501 samples, 500 Hz, bits 16, `SS`, `multiplexGroupLabel ''`, three `codeMeaning ''`, no skew field |
| R0 bulk | three `Int16Array(501)`, `[0]=0`, `[250]=500`, `[500]=1000`, min 0, max 1000 |
| R0 CALIBRATION | `physicalDeltaX 0.002`, `physicalDeltaY 0.001`, `regionLocationMaxX1 501` |
| R0 draw, re-derived | `computeChannelScale` (legacy `ECGViewport.js` 224 to 242) and `computeECGChannelLayouts` (`ECGUtilities.js` 93 to 101): item height 1250 s, plateau 500 of 1250, 0.4 above the baseline, as AC1 and AC6 state |
| R11 = `compose(0, 'Base', { timeSkew: '0.1' })` | 3890 bytes, 36 more than R0. Naturalised channel items carry `ChannelTimeSkew 0.1` on all three, `ChannelSampleSkew` absent |
| R11 module and bulk against R0 | module minus bulk JSON-equal, bulk arrays equal, CALIBRATION equal, `isEcgInstance` true for both. So the draw inputs are identical and AC10's R11 expectation holds |
| R11 bytes against R0 | three inserted 12-byte elements, and with them removed the result still differs from R0 at six offsets, 390, 398, 444, 452, 574 and 696 |
| R0 and R11 under two image ids, same UIDs | the NATURALIZED store returns no skew for R0 and `0.1` for R11, so it keys by image id and the shared UID does not alias |
| AC14 imports | `waveform-readouts`, `-decimation`, `-boundary`, `-geometry`, `-painters`, `-lifecycle` and `remote-waveform.mjs` each define their own builder and import only `viewer_work.mjs`, `aspect.mjs` and in three cases the synthetic DICOMweb helper. None imports `waveform.mjs` or `waveform-refusals.mjs`. `bin/ocelli.sh` line 70 names exactly the nine waveform files |

## Pass 2 disposition

| Pass 2 | Severity | Disposition | Evidence |
|--------|----------|-------------|----------|
| N1 skew tag name | Defect | Closed | Lines 272 to 274 and AC10 (line 301) say Channel Time Skew (003A,0214) `'0.1'` seconds, 50 samples at 500 Hz, every channel item. The Node run confirms the naturaliser names it `ChannelTimeSkew` |
| N2 base record unrecorded | Defect | Closed | R0 defined at lines 253 to 255, counted in AC12 (line 303), Approach step 3 (line 342), Verification (line 405) and Tests (line 457), thirteen records. R1's two passes named in AC12 |
| N3 unchecked second builder | Defect | Reopened | The composer equality and the `longEl` re-export were added (lines 159 to 161, 339 to 341) and the equality holds by execution. The same sentence adds a byte claim about R11 that cannot be satisfied (P1) |
| N4 AC14 shared import | Defect | Closed | AC14 (line 305) and Tests (line 455) name only `waveform.mjs` and `waveform-refusals.mjs` as importers and the other seven as unchanged guards. Confirmed by grep of each file's imports |
| N5 AC8 console scope | Smell | Closed | AC8 (line 299) scopes the capture to the R7 render call and moves init output to a header field, also carried at line 240. `core/dist/esm/init.js` lines 72 and 76 are the unconditional logs and 78 the conditional one |
| N6 AC2 and AC3 showcase half | Smell | Closed | Lines 285 to 288 cite `waveform.mjs` 231 to 237 (`'1 s, 2 mV'` at 237) and 252 to 253, both verified |
| N7 citations | Nitpick | Closed | Line 292 cites `waveform.mjs` 38 and `waveform-refusals.mjs` 37, both the Channel Label line. Line 293 cites line 39, the sensitivity and baseline line. Line 227 cites `clearDisplaySets()` at legacy `ECGViewport.js` 177, verified. Line 491 says the ECG page is the fourth beside `build-page.mjs` 49's three |

Closed 6, reopened 1 (N3 through P1).

## New findings

### P1 Defect. The pre-run assertion that R11 differs from R0 only in the inserted skew element cannot pass

Plan line 341: the driver asserts "that R11's bytes differ from R0's only in the inserted skew element". Lines 162 to 163, 214, 275 to 276 and 565 say R11 is composed "from R0's bytes by adding only the skew element".

Evidence: the builders write explicit lengths. `sequence` writes each item length (`waveform-refusals.mjs` line 26) and wraps the items in `longEl`, whose header carries the sequence length (`viewer_work.mjs` line 198 onward). R11 carries the time skew on every channel item, as line 274 and AC10 require, so it inserts three elements, not one, and each insertion grows its channel item, the Channel Definition Sequence (003A,0200), the group item and the Waveform Sequence (5400,0100). The Node run shows R11 is 36 bytes longer than R0 and, with the three inserted elements removed, still differs from R0 at six offsets (390, 398, 444, 452, 574, 696), which are those six length fields. A correct R11 therefore fails the assertion as written. The implementer must either stop the story on a correct record or weaken the check by hand, and a byte splice of R0 that kept the old lengths would be a malformed record that the naturaliser misreads. The values AC10 depends on are right (module, bulk and CALIBRATION of R11 equal R0's by execution), so only the isolation check is wrong.

Fix: at line 341 replace the second assertion with "and that R11, built by the same composer with only the time skew option, naturalises to R0's naturalised dataset except for `ChannelTimeSkew` 0.1 on each of the three channel items". At lines 162 to 163, 214, 275 to 276 and 565 replace "composed from R0's bytes by adding only the skew element" with "built by the composer that reproduces R0 byte for byte, with only the time skew option added". If a byte-level check is kept, state it as three inserted 12-byte (003A,0214) elements plus the six enclosing length fields each grown by the inserted bytes they contain.

### P2 Nitpick. Line 228 says the builders give distinct UIDs, which R3b and R11 do not

Plan line 228: "Each record's instance is reachable only under its own id, the builders already give distinct UIDs (`waveform-refusals.mjs` line 33)".

Evidence: R3b and R11 are built at index 0 like R0, so all three carry SOP Instance UID `2.25.2656000` and Series Instance UID `2.25.2656100` (lines 33 and 55). The invariant still holds because the NATURALIZED store keys by image id: the Node run returned no skew for R0 and `0.1` for R11 under two ids with the same UIDs. Only the stated reason is false.

Fix: write "the driver gives each record a distinct image id and asserts it, and the NATURALIZED store keys by image id, so R3b and R11 sharing R0's UIDs does not alias".

## Verified as stated

- R0's module, bulk arrays, CALIBRATION and drawn geometry, by execution and re-derivation (table above).
- R11's skew tag, value, unit and channel coverage, and that its draw inputs equal R0's, by execution.
- Composer with no variation `Buffer.equals` R0, by execution.
- `longEl` exported at `viewer_work.mjs` line 198 and used at `waveform-refusals.mjs` lines 34 and 52.
- Case line numbers 71 to 78 for R3 to R10, line 40 for the `bothSkews` line, line 56 for the repeated group.
- AC14's nine files against `bin/ocelli.sh` line 70 and the invocations at 359 to 368, including both `F265_DPR` runs of `remote-waveform.mjs`.
- The lead ruling sections at 531 to 566 are consistent with the body.

## Counts

Defects 1, Smells 0, Nitpicks 1. Pass 2: 6 closed, 1 reopened (N3 through P1).

## Verdict

Not ready, one defect from ready. Every expected value the plan states, R0 and R11 included, matches execution against the pinned package. What remains is the isolation assertion for R11 in Approach step 3, which as written fails on a correct record because the builders encode explicit sequence and item lengths. Rewording that assertion and the four "from R0's bytes" phrases, as P1's fix gives, makes the plan ready for implementation. P2 is a one-line correction.
