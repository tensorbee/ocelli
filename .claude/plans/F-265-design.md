# F-265, Bounded ECG waveform reading and display in the single showcase viewer

**Status**: approved
**Epic ref**: E38.60
**Sprint**: S48
**Estimate**: 6w

This is design round 7. It revises the round 6 plan in place and carries the
lead's rulings from the independent round 6 confirmation, which found 1 defect,
1 smell and 3 nitpicks, all local text changes, and confirmed S1, S2, S3 and
N1 to N7 of round 5 applied, every AC29 number, the cornerstone and F-202
citations, and nothing broken. The round 4, round 3 and round 2 amendments are
cut to each ruling and where it was applied, and the round 1 amendment is a
pointer, per the trim ruling.

## Lead amendment after design round 6

Each ruling plus where it was applied. All five are local text changes and the
confirmation found nothing broken elsewhere.

- **D1, the uncalibrated group takes the status as well as an empty unit.** A
  channel whose unit is empty or whose status contains UNCALIBRATED is in the
  one uncalibrated group, in raw sample units, whatever its code, and every
  other channel is grouped by the closed table. Under the previous code-only
  key, a status-UNCALIBRATED channel coded uV, like the header example's V1,
  would join the voltage union as if its raw integers were uV, change every
  calibrated voltage lane's `pxPerUnit` and draw the 0.1 mV paper grid instead
  of the adaptive grid, contradicting AC13. AC29's mixed fixture gains a fourth
  channel coded uV with status UNCALIBRATED carried raw, asserting the voltage
  group's union and spacings unchanged by it and the lane on the adaptive
  rule, against grouping by code alone. `readWaveformPoint` and
  `caliperReadout` return no unit for that channel, per AC11's label rule.
  Applied in item 8, item 3, item 2, the consumer map, AC29 and the round 5
  S2 summary.
- **S1, `paperGridPx`'s parameters named.** Its `unit` is the group key and its
  `groupRange` is the group's fixed-unit union range, and the
  `Math.max(1, groupRange)` floor and the flat-union `[-1, 1]` fallback apply
  in the caller's group fit, before the call, so the mV-first wrong
  implementation is caught by the browser case, not by the `paperGridPx` unit
  test, and the separate mV lane unit assertion is dropped as a duplicate of
  the uV call. Applied in item 3, item 8, AC29 and the Tests table.
- **N1.** The blank line before "Lead amendment after design round 1".
- **N2.** Item 6 states the post-release state after the second `release_body`
  call: `alloc` returns a nonzero address and `waveform_staged` refuses
  `waveform-none`.
- **N3.** The Tests table's `remote_waveform.rs` row states the
  reader-refusing stage releasing the body, keeping nothing and leaving the
  next `alloc` nonzero.

## Lead amendment after design round 5

Each ruling plus where it was applied.

- **S1, the normalised unit is fixed per quantity, never the first lane's.**
  The voltage group is in uV, 1 mV = 1000 uV and 1 V = 10^6 uV, the pressure
  group in its own exact code such as mm[Hg], the uncalibrated group in raw
  units, so `Math.max(1, groupRange)` and the `[-1, 1]` fallback apply in that
  fixed unit whatever the channel order. AC29 gains the mV-first variant with
  a 0.6 mV union: `150 / (600 * 1.25) = 0.2` px per uV, a 20 px minor and a
  100 px major, against the floor-applied-in-the-first-lane's-mV wrong
  implementation, which clamps to 1000 uV and draws a 12 px minor. Applied in
  item 8 and AC29.
- **S2, the group key is a closed table.** `{uV, mV, V}` form the voltage
  group in uV with the factors 1, 1000 and 10^6, every other non-empty code
  forms a group keyed by its exact code string, mm[Hg] its own, and a channel
  whose unit is empty or whose status contains UNCALIBRATED is in the one
  uncalibrated group, in raw sample units, whatever its code, the status arm
  added by round 6 D1. Replaces the prefix-stripping sentence.
  Applied in item 8.
- **S3, the post-release state is observed.** After `release_body` returns 1,
  `alloc` returns a nonzero address and `waveform_staged` refuses with
  nothing staged. AC22's tests gain the post-release assertions and its wrong
  implementations gain a `release_body` that reports 1 but keeps the record.
  Applied in item 6 and AC22.
- **N1.** The stored-range-after-toggle citation is
  `ECGViewportLegacyAdapter.js:7` to `:22`, the toggle changing only
  `visibleChannels`, and `CanvasECGRenderPath.js:104`, the render reading
  `currentCamera.valueRange`, with `ECGViewport.js:169` kept for reset only.
  Item 8.
- **N2.** AC19 states `readWaveformPoint`'s x is the raw device-pixel
  coordinate with no half-pixel centre and the browser case drives the event
  at the coordinate mapping to 368.0.
- **N3.** AC1's request log is read after the thumbnail draws and before the
  selection and holds no /waveform and no /preview.
- **N4.** AC26 adds that no waveform timing is published under Open question
  2 (b) and the waveform-timing-claim wrong implementation.
- **N5.** A reader refusal refuses `stage_body` with the reader's code,
  releases the body and keeps nothing, the next `alloc` nonzero, and
  `waveform_staged` loses its reader-code arm. Item 6, the state table and
  AC22.
- **N6.** AC11's group sentence names the physical-quantity group and the
  voltage pair.
- **N7.** The Tests table gains the remote unit row's lifecycle assertions,
  the `paperGridPx` row names the mV and mm[Hg] lanes, and grouping and
  conversion are stated as covered by the browser case.

## Lead amendment after design round 4

Each ruling plus where it was applied, the full text folded into the body
sections it produced (2 defects, 6 smells, 8 nitpicks, all local text changes).
**DF1** the group key is the physical quantity, item 8, AC11, AC29. **DF2**
the stage state under the ticket rule (`F-202-design.md:1140`), item 6, AC22.
**SM1** the group range is the union range, item 8, AC29. **SM2** floor and
fallback at group level, `laneHeightPx` defined, item 8, AC29. **SM3** AC19
states the view and the driven x. **SM4** the time grid origin, item 8, AC16.
**SM5** the thumbnail in AC1. **SM6** the (a) write set gains the runner
beside `subjects.json`, Dependencies. **N1 to N8** applied in place: the 263
sample floor, the limit sentence, the `amplitudeScale` and `groupRange`
naming, the one-axis caliper default, AC13's comma, `gate wasm`, the
departures additions, OQ2 (b) naming AC26, blank lines before the headings.

Written in the shared design worktree at `0f6e4558`, branch `work/s48-design`
(`git rev-parse HEAD`, `git branch --show-current`, re-run this session). Dependencies:
F-245 integrated at `ac962c64` (`CURRENT_SPRINT.md` line 45), F-202 approved and pending
(lines 10 and 43), F-017 done (`BACKLOG.md` line 137, row 448 is this story). The
allocation note (`allocation.json` line 5904) requires the detailed DICOM design before
implementation and authorizes no runtime parity or clinical interpretation claim. Every
tree fact this round touches was re-checked this session with the named command, the
rest stand from the round 2 to 5 checks. The pinned
cornerstone3D 5.8.2 tree is at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs/`,
and this worktree has no `tools/oracle/node_modules` (`ls tools/oracle`). The DICOM
quotations are from the current edition 2026d: the C.10.9 table and the A.34.4 content
constraint pages were re-fetched in round 5, the rest stand from the round 2 and 3
fetches. pydicom 3.0.2 was re-read this session (`waveforms/numpy_handler.py` lines 144 and
211 to 214, at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/.venv/lib/python3.12/site-packages/pydicom/`
). The tree pins `dicom-parser` 0.10.0 and `dicom-dictionary-std` 0.10.0 (`Cargo.lock`
lines 313 and 274), and the plan cites those versions' files and lines.

## Lead amendment after design round 3

- **D1, no Rust change for the canvas handback.** Round 2's D5 option (a) is dropped: no
  `invalidateCpuCanvas` export, no `Session::invalidate_cpu`, and `canvas.rs` and
  `session.rs` leave the write set. Every commit path already bumps the CPU raster:
  `commit_current_frame` (`crates/ocelli-wasm/src/session.rs:304`, call at `:328`) and
  `show_resident` (`:461`, `:512`) call `adopt_cpu_source`, which calls
  `note_new_source` (`crates/ocelli-render/src/cpu.rs:266` to `:271`), setting
  `needs_draw` and clearing `settled`, and any applied command calls
  `note_command_changed` then `begin_interaction` (`session.rs:671`, `:737` to `:744`,
  `configure_stack` at `:292`). F-202's one routing path (`F-202-design.md:1768`)
  commits before it publishes. AC27 asserts the return to image A through that path, its
  wrong implementation a worker that republishes without a commit. The `publishCpu*`
  suppression, the worker's canvas reference and the resize redraw stand. Applied in
  Scope item 6, Compatibility, Dependencies, the state and ownership tables, AC27, the
  boundary section and the LLD impact.
- **D2, the floor keeps relative amplitudes.** Cornerstone uses one global
  `channelScale` over every channel (`ECGUtilities.js:63` to `:74`, `:114`, `:120` to
  `:121`, generic `ECGViewport.js:55` to `:58`). Leads in one physical quantity group
  after UCUM normalisation share one `pxPerUnit` fitted from the group's union range,
  the min of every lane's min and the max of every lane's max, per group only across
  quantities, named as the departure, corrected by round 4's DF1 and SM1 from this
  bullet's widest-single-lane wording. Round 2's D4 and item 8 are corrected and
  AC29 reworked. Applied in Scope item 3, item 8, AC29, the departures, the floor.
- **D3, the grid follows zoom.**
  `paperGridPx(laneHeightPx, groupRange, unit, amplitudeScale)` uses the effective pixels
  per unit, and AC29 adds the view's amplitudeScale 2 giving `{24, 120}`
  (recomputed). The time grid: 0.04 s minor and 0.2 s major at `deviceWidth / timeSpan`
  on the 8 px floor, hand case 600 px over 10 s gives 2.4 px minors skipped and 12 px
  majors (recomputed), redrawn on timeSpan zoom. Round 2's S4 "fixed under zoom" covers
  lane positions and labels only. Applied in Scope item 8, AC16, AC29.
- **D4 and Open question 2, the bench subject.** Option (a) as written turns
  `gate bench` red at completion (`scripts/bench_check.py:245` to `:249` refuses a done
  story with no runner). Rewritten: (a) the row plus
  `tools/bench/src/runners/viewer_ecg_first_draw.mjs` in the write set and an AC, (b) no
  row, the absence named in the More row and a proposed follow-up row for the
  coordinator. Recommendation (b). Applied in Open questions and the write set. **D5 and
  Open question 4, the thumbnail.** Modality text only, from the inspect `modality`
  field (`preview.rs:3511`), no channel count. Cornerstone renders no ECG thumbnail
  (`loadImageToCanvas.js:8` to `:60` has no waveform branch, an ECG becomes a plain
  `BaseDisplaySet`, `createDisplaySetFromGroup.js:66` to `:75`). OQ4 closed. Applied in
  Scope items 5 and 9, Open questions.
- **S1, AC19's fixture.** Pointer at t = 0.5244 s: `(0.5244 - 0.025) * 500 = 249.7`
  rounds to 250, floors to 249. Fixture: channel 1, AC3's calibration, stored 1000 at
  250, stored 0 at 249 (reads -1.5), at least 263 samples. Ignoring the offset reads
  262. Applied in AC19.
- **S2, AC12 is two fixtures.** The padding word only, NaN with no refusal, and the same
  record plus a non-padding inconsistent word `0x1FFF` refusing `waveform-sign-bits`.
  `0x0FFF` is not the padding word. Applied in AC12 and Scope item 1.
- **S3, the caliper default.** Cornerstone's caliper shows one axis by default
  (`UltrasoundDirectionalTool.js:23` `displayBothAxesDistances: false`, `:398`, `:434`
  to `:441`), both only with that option (`:426` to `:432`). Ocelli showing both is at
  or above the floor. Applied in the floor paragraph and AC17.
- **S4, the message list.** Item 11 names `waveform` and `ecg-view` only, the readout
  request and reply being fields of the `ecg-view` batch. Applied in item 11, Scope item
  6, the consumer map, AC23.
- **S5, the staged body is released.** The waveform branch releases the staged body and
  boundary once the record is built, reconciled with F-202's slot ticket rule
  (`F-202-design.md:1140`, `release_body` at `:1094` to `:1096`, `:1153` to `:1155`).
  AC22 asserts the body is freed. Applied in Scope item 6 and AC22. **S6.** The render
  wasm size paragraph is moot with D1 and is removed. Applied in Compatibility, AC25 and
  Verification.
- **S7, the view state.** Wheel anchor: the pointer's canvas point, as
  `setZoom(zoom, canvasPoint)` (generic `ECGViewport.js:105` to `:115`). Amplitude
  anchor: each lane's zero line. `amplitudeOffset` unchanged by a zoom. The x-pan sign
  defined. `WaveformView` carries one time unit, seconds, AC16 rewritten in it. Applied
  in item 7, AC16. **S8, the lane range.** `laneRange = max(0, max) - min(0, min)` over
  finite samples only, NaN excluded, with cornerstone's flat-lane fallback `[-1, 1]` and
  `Math.max(1, range)` (`ECGUtilities.js:50` to `:74`, `:114`), the floor and the
  fallback moved to the group result by round 4's SM2. Applied in item 8 and
  AC29.
- **N1 and N2.** The PS3.6 cross-check names dicom-dictionary-std 0.10.0, the pinned
  version (PS3.6 paragraph). The UID range is `uids.rs` 1705 to 1722, naming the two
  9.100 extras, Waveform Presentation State Storage and Waveform Acquisition
  Presentation State Storage (`uids.rs:1709` and `:1710`), neither in the reviewed set
  (SOP class list).
- **N3 to N7.** The CPU raster file written in full, `crates/ocelli-render/src/cpu.rs`
  (D1, Scope item 6). The limit sentence reads "longer than 1747.625 s (349,525
  samples per channel)" (documentation impact, AC26). C.10.9.1.8 no longer a source of
  expected values (below the acceptance inventory, the Tests table). `paperGridPx` in
  Approach step 2 (Approach). Inbound messages carry no transfer (AC23).
- **N8.** `timeSpan = max_c(offset_c) + samples / fs - min_c(offset_c)`. Applied in
  Scope item 3 and AC16. **N9.** OQ4 is closed anyway.

## Lead amendment after design round 2

Each ruling plus where it was applied. Full text in the round 3 history.

- **D1, the SOP class admission.** Exactly the five `isEcgInstance` classes (9.1.1,
  9.1.2, 9.1.3, 9.2.1, 9.3.1), routed by `defaultDisplaySetSplitRules.js:13` to `:18`
  and `createDisplaySetFromGroup.js:67`. Every other reviewed class refuses
  `waveform-class`, AC14's refusals are 9.6.1 and 9.1.4. Applied in the cornerstone
  list, Scope item 1, AC14, the floor. OQ1 closed.
- **D2, the readout snaps to the signal.** `index = round((t - offset) * fs)`, a named
  departure from cornerstone's continuous pointer height. Applied in Scope item 3, AC17,
  AC19. **D3, the default window.** Full-duration fit, `displayScaleMmPerS` carried and
  not applied. Applied in Scope items 2 and 3.
- **D4, the uV grid and AC29.** Added, since corrected by round 3's D2 and D3. Applied
  in Scope item 3, AC29, the Tests table.
- **D5, the canvas handback.** Superseded by round 3's D1. The suppression flag, the
  canvas reference and the resize redraw stand. Applied in Scope item 6, the state and
  ownership tables, AC27, AC28.
- **D6, retention is not parseCount.** AC22's retention test holds only the record
  bytes, the UID triple and the kind. Applied in AC22.
- **D7, the write set and concurrent writers.** Per file below. F-265 builds after
  F-202. `F-273-design.md` is never opened. Applied in Dependencies.
- **S1, OW arrives decoded.** dicom-rs decodes OW to native u16, no reader swap, OB
  under LE read as LE words. Applied in Scope item 1, AC5.
- **S2 and S3.** Both skews absent is zero skew, named in the More row, with a fixture
  (Scope item 1, AC10, AC26). Padding compared before the sign rule, with a fixture
  (Scope item 1, AC12).
- **S4, AC16's derivations.** `amplitudeOffset` device pixels positive up, the wheel
  factor defined, the fixed-lanes departure named. Since revised by round 3's D3 and S7.
  Applied in item 7, AC16.
- **S5, sweepSpeed is type only.** Applied in the floor, the non-goals, AC26. **S6,
  AC8's refusal fixtures.** SB, US and SS 8-bit refuse `waveform-interpretation`, bits
  stored 0 and 17 refuse `waveform-bits-stored`, cornerstone's empty-lane draw the wrong
  implementation, OQ3 closed as refuse. Applied in Scope item 1, AC8.
- **S7, the label order.** Channel Label, then Code Meaning, then `Channel N`, a named
  departure. Applied in item 3, the departures, AC11.
- **S8, the readout rides the batch.** Since revised by round 3's S4 and N7. Applied in
  Scope item 6, AC23.
- **S9, the limit named in the documents.** Applied in the documentation impact and
  AC26, now in round 3's N4 seconds form. **N1 to N4.** The calibration wrong
  implementation, the AC5 big-endian stream, 0-based columns in ascending order, and the
  refusal-code unit test. Applied in AC3, AC5, AC18, the Tests table.

## Lead amendment after design round 1

History only. Every round 1 ruling is folded into the body section it produced and none
is cited by number anymore. The full text is in the round 3 plan's history.

## Operator decision, 2026-11-14

The operator chose no ECG benchmark entry or timing claim now. Name the missing runner in More and file follow-up F-285 (unscheduled). Existing image timings do not establish waveform performance. OQ2 is closed as option(b).

## Normative source, transcribed

### DICOM PS3.3 C.10.9, the Waveform Module

Fetched in round 5 from
`https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.9.html`.
The module opens: "A waveform consists of one or more multiplex groups, each
encoded into an Item in the Waveform Sequence. All channels within a
multiplex group are synchronously digitized at a common sampling frequency."
The rows this story reads, with tag and type exactly as the table carries
them.

```text
Waveform Sequence            (5400,0100) 1   One or more Items, each one
                                              multiplex group. Ordering
                                              significant for external
                                              reference.
Number of Waveform Channels  (003A,0005) 1   Number of channels for this
                                              multiplex group.
Number of Waveform Samples   (003A,0010) 1   Number of samples per channel in
                                              this multiplex group.
Sampling Frequency           (003A,001A) 1   Frequency in Hz.
Multiplex Group Label        (003A,0020) 3   Label for multiplex group.
Channel Definition Sequence  (003A,0200) 1   One Item per channel. Ordering
                                              significant for reference to
                                              specific channels.
Channel Label                (003A,0203) 3   Text label for channel, which
                                              may be used for display
                                              purposes.
Channel Status               (003A,0205) 3   One or more values for the
                                              status of this channel within
                                              this SOP Instance. Defined
                                              Terms: OK, TEST DATA,
                                              DISCONNECTED, QUESTIONABLE,
                                              INVALID, UNCALIBRATED,
Channel Source Sequence      (003A,0208) 1   A coded descriptor of the
                                              waveform channel source. Only a
                                              single Item shall be included.
Channel Sensitivity          (003A,0210) 1C  Nominal numeric value of unit
                                              quantity of sample. Required if
                                              samples represent defined (not
                                              arbitrary) units.
Channel Sensitivity Units
  Sequence                   (003A,0211) 1C  Required if Channel Sensitivity
                                              is present. Only a single Item.
                                              DCID 82 Measurement Unit.
Channel Sensitivity
  Correction Factor          (003A,0212) 1C  Required if Channel Sensitivity
                                              is present.
Channel Baseline             (003A,0213) 1C  Required if Channel Sensitivity
                                              is present.
Channel Time Skew            (003A,0214) 1C  Required if Channel Sample Skew
                                              is not present.
Channel Sample Skew          (003A,0215) 1C  Required if Channel Time Skew is
                                              not present.
Channel Offset               (003A,0218) 3   Additional offset of first
                                              sample of channel to be used in
                                              aligning multiple channels for
                                              presentation or analysis, in
                                              seconds.
Waveform Bits Stored         (003A,021A) 1   Number of significant bits
                                              within the waveform samples
                                              (per Channel Definition item).
Waveform Bits Allocated      (5400,1004) 1   Size of each waveform data
                                              sample within the Waveform
                                              Data.
Waveform Sample
  Interpretation             (5400,1006) 1   Data representation of the
                                              waveform data points.
Waveform Padding Value       (5400,100A) 1C  Value of waveform samples
                                              inserted in channels when input
                                              is absent or invalid. Required
                                              if acquisition equipment inserts
                                              padding.
Waveform Data                (5400,1010) 1   Encoded data samples - channel
                                              multiplexed.
Waveform Data Display Scale  (003A,0230) 3   The recommended time-based
                                              waveform data display scale in
                                              units of mm/s.
```

C.10.9.1.4.2, the calibration sentences, verbatim.

```text
Channel Sensitivity (003A,0210) is the nominal value of one unit (i.e., the
least significant bit) of each waveform sample in Waveform Data (5400,1010).
It includes both the amplifier gain and the analog-digital converter
resolution. It does not relate the vertical scaling of a waveform on a
particular display.

Channel Sensitivity Correction Factor (003A,0212) is the ratio of the actual
(calibrated) Value to the nominal channel sensitivity specified in Channel
Sensitivity (003A,0210). Thus a waveform sample value multiplied by the
Channel Sensitivity value provides the nominal measured value in Channel
Sensitivity Units, and that nominal value multiplied by the Channel
Sensitivity Correction Factor provides the calibrated measured value.
```

C.10.9.1.4.2's Channel Baseline row, from the table above: "Offset of encoded
sample Value 0 from actual 0 using the units defined in the Channel
Sensitivity Units Sequence (003A,0211)." The combination of the three
attributes into one formula is this plan's decision, recorded under "What
the specification does not cover".

C.10.9.1.5 and Table C.10-10, verbatim in the rows this story reads.

```text
Waveform Bits Allocated (5400,1004) specifies the number of bits allocated
for each sample, and Waveform Sample Interpretation (5400,1006) specifies the
data representation of each waveform sample. Waveform Bits Allocated shall be
a multiple of 8.

16  SS  signed 16 bit linear
16  US  unsigned 16 bit linear
```

C.10.9.1.6, Waveform Padding Value, verbatim, from the round 2 and 3 fetches.

```text
Equipment that produces digitized waveform curves may encode a specific value
when the source is disconnected or otherwise invalid. This value is encoded
like the Waveform Data (5400,1010) with one sample only.

The Waveform Padding Value need not be within the range specified by the
Channel Minimum and Maximum Data Values.
```

C.10.9.1.7, the encoding, verbatim.

```text
Each sample shall be encoded using the defined Waveform Sample
Interpretation (5400,1006), using the defined number of Waveform Bits Stored
(003A,021A) right justified in the sample. If the number of Waveform Bits
Stored is less than the number of bits in Waveform Bits Allocated, the sign
bit shall be extended to the highest order bit of the data sample.

Data values are encoded interleaved, incrementing by channel and then by
sample (i.e., C1S1, C2S1, C3S1, and so on to CnS1, C1S2, C2S2, C3S2, and so
on to CnSm), with no padding or explicit delimitation between successive
samples. Cx denotes the channel defined in the Channel Definition Sequence
(003A,0200) Item in Item number x.
```

The original sentence writes the elision with an ellipsis character and the
note below writes "samples. see PS3.5" where the standard writes a semicolon,
normalised here because `scripts/prose_check.py` covers this plan, the same
normalisation the approved F-017 plan records for its quotations
(`.claude/plans/F-017-design.md` lines 10 to 11, read this session). No other
word is changed. C.10.9.1.7's second note: "The sign bit extension rule
differs from the rules for pixel data, which do not require sign
extension."

C.10.9.1.8, Waveform Data Display Scale, verbatim, from the round 2 and 3 fetches.

```text
Waveform Data Display Scale (003A,0230) specifies the recommended display
scale in the time dimension for the waveform data in units of mm/s. The
display application needs to know the horizontal pixel scaling of the display
device to effectively apply this Attribute. Waveform Data Display Scale
(003A,0230), divided by Sampling Frequency (003A,001A), times the display
scaling in pixels/mm gives the number of horizontal pixels between subsequent
samples.

How the display application renders samples at fractional pixel spacing is
implementation dependent.
```

With its worked note: for 400 Hz, 25 mm/s and 4.1 pixels/mm, "the
horizontal interval between samples is 25 / 400 * 4.1 = 0.25625
pixels".

### DICOM PS3.3 A.34.4, the General ECG IOD

Fetched in round 5. A.34.4.3, Table A.34.4-1, the modules: Patient (M),
Study (M), Series, General Series (M), Equipment (M), Waveform, Waveform
Identification C.10.8 (M), Waveform, Waveform C.10.9 (M), Acquisition
Context C.7.6.14 (M), Waveform Annotation C.10.10 (C, required if
annotation is present), SOP Common C.12.1 (M). The content constraints,
verbatim, one sentence each.

```text
A.34.4.4.1  The Value of Modality (0008,0060) shall be ECG.
A.34.4.4.2  The number of Waveform Sequence (5400,0100) Items shall be
            between 1 and 4, inclusive.
A.34.4.4.3  The Value of Number of Waveform Channels (003A,0005) in each
            Waveform Sequence (5400,0100) Item shall be between 1 and 24,
            inclusive.
A.34.4.4.4  The Value of Sampling Frequency (003A,001A) in each Waveform
            Sequence (5400,0100) Item shall be between 200 and 1000,
            inclusive.
A.34.4.4.5  For Channel Source Sequence (003A,0208) in each Channel
            Definition Sequence (003A,0200) Item DCID 3001 "ECG Lead" shall
            be used.
A.34.4.4.6  The Value of Waveform Sample Interpretation (5400,1006) in each
            Waveform Sequence (5400,0100) Item shall be SS.
```

### DICOM PS3.6, the VRs and the SOP classes, and PS3.5 6.2 on OB and OW

Fetched from `part06/chapter_6.html` in the round 2 and 3 fetches and cross-checked against
`dicom-dictionary-std 0.10.0 src/tags.rs` (the standard dictionary the
tree's dicom-rs objects carry), the version `Cargo.lock` line 274 pins
(N1). The 12-lead A.34.3 and ambulatory A.34.5 content constraints are not
transcribed and not enforced, per not-covered item 2.

```text
Waveform Data (5400,1010)            OB or OW
Waveform Padding Value (5400,100A)   OB or OW
Number of Waveform Samples (003A,0010)  UL
Sampling Frequency (003A,001A)       DS
Waveform Bits Allocated (5400,1004)  US
Waveform Sample Interpretation (5400,1006)  CS
Channel Sensitivity (003A,0210)      DS
Channel Sensitivity Correction Factor (003A,0212)  DS
Channel Baseline (003A,0213)         DS
```

PS3.5 6.2, from the round 2 and 3 fetches, verbatim on the two VRs this story must
distinguish.

```text
OB   Other Byte
     An octet-stream where the encoding of the contents is specified by the
     negotiated Transfer Syntax. OB is a VR that is insensitive to byte
     ordering (see Section 7.3). The octet-stream shall be padded with a
     single trailing NULL byte value (00H) when necessary to achieve even
     length.

OW   Other Word
     A stream of 16-bit words where the encoding of the contents is specified
     by the negotiated Transfer Syntax. OW is a VR that requires byte
     swapping within each word when changing byte ordering (see Section 7.3).
```

The waveform sample bytes are therefore little-endian or big-endian words
following the file's transfer syntax when the VR is OW. PS3.5 chapter 8's
encapsulation rules are written about Pixel Data, not about Waveform Data.

The Channel Sensitivity Units Sequence items are from DCID 82. PS3.16 CID 82,
from the round 2 and 3 fetches: "Context Group ID 82 comprises the case-sensitive codes
of UCUM. See Section 7.2.2."

The waveform storage SOP classes, from `dicom-dictionary-std 0.10.0
src/uids.rs` lines 1705 to 1722, the sixteen 9.x storage classes with the
two 9.100 entries between them, Waveform Presentation State Storage and
Waveform Acquisition Presentation State Storage at `uids.rs:1709` and
`:1710`, neither in the reviewed set, and line 1627 (601.5), the version
`Cargo.lock` line 274 pins, read this session, matching PS3.6 (N2).

```text
1.2.840.10008.5.1.4.1.1.9.1.1   12-lead ECG Waveform Storage
1.2.840.10008.5.1.4.1.1.9.1.2   General ECG Waveform Storage
1.2.840.10008.5.1.4.1.1.9.1.3   Ambulatory ECG Waveform Storage
1.2.840.10008.5.1.4.1.1.9.1.4   General 32-bit ECG Waveform Storage
1.2.840.10008.5.1.4.1.1.9.2.1   Hemodynamic Waveform Storage
1.2.840.10008.5.1.4.1.1.9.3.1   Cardiac Electrophysiology Waveform Storage
1.2.840.10008.5.1.4.1.1.9.4.1   Basic Voice Audio Waveform Storage
1.2.840.10008.5.1.4.1.1.9.4.2   General Audio Waveform Storage
1.2.840.10008.5.1.4.1.1.9.5.1   Arterial Pulse Waveform Storage
1.2.840.10008.5.1.4.1.1.9.6.1   Respiratory Waveform Storage
1.2.840.10008.5.1.4.1.1.9.6.2   Multi-channel Respiratory Waveform Storage
1.2.840.10008.5.1.4.1.1.9.7.1   Routine Scalp Electroencephalogram Waveform Storage
1.2.840.10008.5.1.4.1.1.9.7.2   Electromyogram Waveform Storage
1.2.840.10008.5.1.4.1.1.9.7.3   Electrooculogram Waveform Storage
1.2.840.10008.5.1.4.1.1.9.7.4   Sleep Electroencephalogram Waveform Storage
1.2.840.10008.5.1.4.1.1.9.8.1   Body Position Waveform Storage
1.2.840.10008.5.1.4.1.1.601.5   Ultrasound Waveform Storage
```

### The tree's reviewed waveform class set

`packages/core/src/tid2010.ts` lines 172 to 191 (read this session) carries
the reviewed set: "The storage SOP classes whose IOD Module Table includes the
Waveform Module, C.10.9, which a key object references as a WAVEFORM item,
row 9." followed by `const WAVEFORM_CLASSES = new Set<string>([` at line 175
with sixteen entries at 176 to 191, the sixteen 9.x classes above, 601.5
not among them (N2). `docs/lld/key-object.md` line 6 states the membership
rule and says "There is no patient module and no Rust twin." A grep for
`1.2.840.10008.5.1.4.1.1.9` over `crates/` this session returned nothing,
so there is no Rust counterpart to call. The Rust reader transcribes the
same sixteen UIDs and names those lines as the source of record.

`docs/hld/B-parity-surface.md` line 24, the row this story moves.

```text
| Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
```

`docs/hld/A-spike-gates.md` line 28, gate A5.

```text
A5  Are WSI and ECG viewports in scope?  Marked DEFER in the parity
    checklist. A product decision that moves the Phase 1 total
```

The operator's S48 allocation of F-265 is that product decision, in the
allocation note. A5 is resolved for ECG by this story's existence, not by
a new spike.

`docs/hld/03-architecture-and-crates.md`, section 3, line 24, verbatim. "The
shell is TypeScript on the main thread: DOM and pointer events, the SVG
annotation layer, tool interaction state, framework bindings, and DICOMweb
fetch and authentication. The core is Rust running in workers. Between them
sits a deliberately narrow boundary carrying commands down, bulk bytes down,
and events up." The waveform parse and calibration are core arithmetic. The
trace, grid and label draw is presentation.

`docs/hld/05-rendering.md`, section 7, line 20, quoted inside this
fence, the HLD's own sentence carrying a semicolon the prose may not.

```text
Two capability tiers, one codebase. Tier A is WebGPU: compute shaders,
storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's
downlevel profile: fragment shaders only, no compute, no storage buffers, a
conservative 3D-texture floor of 256. Every feature declares the tier it
needs; the tier resolves once at startup.
```

Deviation D-07 adds tier C.

`docs/hld/23-performance-rules.md`, section 26, lines 20 to 27, the
rules this story's draw and record paths are held to.

```text
No allocation in the render loop.
One queue.submit() per frame.
Prefer a uniform update to a texture update. Window/level is thirty-two
bytes, not a re-upload.
Batch pointer events into one command buffer per animation frame. Never
cross the boundary per event.
Measure with the benchmark harness before optimising anything.
```

`docs/hld/21-worker-protocol.md` section 24, the three roles and the
message lines, as transcribed in the approved F-202 plan. The ECG route
adds no new role and no new cross-boundary line shape: it reuses the page
to decode worker stage, the page's MessageChannel and the render worker's
owned canvas.

### cornerstone3D 5.8.2, the behaviours this story is measured against

All read on the pinned tree at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs/`.
Line numbers are from those files. The citations the round 6 rulings touch were
re-read this session, the rest stand from the round 2 to 5 reads. The two
ECGViewport files are distinct and
are cited separately (N1).

1. `metadata/dist/esm/utilities/metadataProvider/ecgFromInstance.js`.
   `buildEcgModuleFromInstance` starts at line 103, `const group =
   groups[0]` at line 108: the first multiplex group only, no refusal of
   a second. Defaults at 109 to 114: `SamplingFrequency ?? 1`,
   `WaveformBitsAllocated ?? 16`, `WaveformSampleInterpretation ?? 'SS'`,
   `MultiplexGroupLabel ?? ''`. The only channel label is
   `srcSeq?.CodeMeaning ?? ''` at line 119. `convertBuffer` at 11 to 34
   handles `bits === 16 && type === 'SS'` and returns `[]` otherwise,
   with `const length = Math.min(data.length, totalBytes)` at line 17
   truncating extra or missing bytes silently. **There is no SOP class
   check in this file**, the check lives in the display-set layer, item
   13. A non-16-bit-SS instance routed here draws empty lanes and the
   ECGHelpers warn of item 2 fires on the same shape. The provider at
   181 to 189 keys on `instance.WaveformSequence` (line 183), the
   calibration provider at 192 to 220 on `instance?.WaveformSequence`
   (line 194). The synthesized calibration region at 203 to 218 carries
   `physicalDeltaX = 1 / (samplingFrequency || 1)` (line 201),
   `physicalDeltaY = 0.001` (line 202), `physicalUnitsXDirection: 4`
   (line 214, seconds below), `physicalUnitsYDirection: -1` (line 215,
   mV), `referencePixelY0 = ECG_AMPLITUDE_OFFSET` 32768 (lines 191 and
   211), `regionLocationMaxY1 = 65535` (line 209).
2. `dicom-image-loader/dist/esm/imageLoader/wadors/metaData/ECGHelpers.js`
   25 to 49: the same `convertBuffer` (the `Math.min` truncation at line
   31), and on any other form it warns
   `[ECGHelpers] Unsupported waveform format` and returns `[]` (line 47).
   Its tag table at 4 to 16 names WaveformSequence (5400,0100),
   NumberOfWaveformChannels (003A,0005), NumberOfWaveformSamples
   (003A,0010), SamplingFrequency (003A,001A), MultiplexGroupLabel
   (003A,0020), ChannelDefinitionSequence (003A,0200),
   ChannelSourceSequence (003A,0208), CodeMeaning (0008,0104),
   WaveformBitsAllocated (5400,1004), WaveformSampleInterpretation
   (5400,1006) and WaveformData (5400,1010), and reads no sensitivity,
   baseline, skew or display scale. `getECGModule` at 142 to 179 reads
   `waveformSeqItems[0]` (line 147) and falls back to bits 16, SS and the
   label ECG at 151 to 153.
3. `core/dist/esm/utilities/ECGUtilities.js`. `ECG_SECONDS_WIDTH = 150`
   (line 3), `ECG_CHANNEL_SPACING = 5` (line 4), the colour table at 5 to
   12 (`gridMajor '#7f0000'`, `gridMinor '#3f0000'`, `baseline '#7f4c00'`,
   `trace '#ffffff'`, `label '#ffff00'`, `background '#000000'`).
   `computeECGMinMax` at 50 to 62 runs over the raw channel data.
   `computeECGChannelLayouts` at 93 to 109: item height
   `(max - min) * channelScale * 1.25` plus the 5 unit spacing, baseline
   `yOffset + channel.min * channelScale`. `computeECGRenderMetrics` at
   110 to 134: `ecgWidth = ceil((windowMs / 1000) * 150)`, aspect
   fallback `2 / 3`, `channelScale = heightPerChannel / (range * 1.25)`,
   centred offsets. `drawECGGrid` at 135 to 177: `minLineSpacing = 8`
   (line 140), `horizontalGridUnit = 100` doubling while
   `horizontalGridUnit * channelScale < minLineSpacing` (141 to 144),
   minor verticals every `ECG_SECONDS_WIDTH / 25` and majors every
   `ECG_SECONDS_WIDTH / 5` (147 to 148), minors skipped where
   `round(y / minorH) % 5 === 0` (line 153). The comparison is against
   world units: the canvas is under a `setTransform` with the world to
   canvas ratio, so 8 is **not** a device pixel count. `drawECGTraces` at
   178 to 205: a baseline stroke per lane, then
   `x = ((index - startIndex) * ecgWidth) / sampleCount` and
   `y = baseline - channel.data[index] * channelScale * amplitudeScale`.
   `drawECGLabels` at 206 to 217: `14 / worldToCanvasRatio` px monospace,
   black box, yellow text, at each lane's top left.
   `ensureECGCanvasSize` at 218 to 228 sizes the backing by
   `devicePixelRatio`. The lane name is the Channel Source Sequence's
   Code Meaning only (24 to 26).
4. `core/dist/esm/RenderingEngine/GenericViewport/ECG/ECGViewport.js`
   (the generic viewport). `setDisplaySets` at 42 to 63 sets
   `visibleChannels` to all indexes, `lineWidth: 1`, `amplitudeScale: 1`,
   `showGrid: true` (47 to 54), `timeRange: [0, durationMs]` and
   `valueRange` the raw channel min and max (55 to 58).
   `setZoom(zoom, canvasPoint)` at 105 to 115, `getPan` and `setPan(pan)`
   at 116 to 125. `getImageData` at 191 to 227 presents the fake volume
   `[nSamples, 65536, nChannels]` with `amplitudeOffset = 32768` (line
   202) and `Modality: 'ECG'` (line 225). `loadWaveformData` at 236 to
   242 validates the data shape only, never the SOP class.
5. `core/dist/esm/RenderingEngine/ECGViewport.js` (the legacy viewport, a
   different file). `setDisplaySets` at 197 to 202,
   `setChannelVisibility(index, visible)` at 203 to 211,
   `setProperties(props)` accepting `visibleChannels` at 252 to 262,
   `resetProperties()` at 263 to 271.
6. `core/dist/esm/RenderingEngine/GenericViewport/ECG/CanvasECGRenderPath.js`.
   `computeTimeWindow` at 79 to 92: `startIndex =
   clamp(floor((startMs / 1000) * fs))` and `endIndex =
   clamp(ceil((endMs / 1000) * fs))`. `drawFrame` at 93 to 144 draws
   background, grid, traces, labels in that order under one
   `setTransform(effectiveRatio * dpr, 0, 0, effectiveRatio * dpr, ...)`
   at line 121, one uniform scale for both axes, firing
   `IMAGE_RENDERED`.
7. `core/dist/esm/RenderingEngine/GenericViewport/ECG/ECGResolvedView.js`:
   `withZoom(zoom, canvasPoint)` at line 57 and `withPan(pan)` at line 77.
   `ecgViewportCamera.js` 3 to 8 and 14 to 21: the default view state is
   `scale: 1, scaleMode: 'fit'`.
8. `core/dist/esm/enums/ViewportType.js` 13 and 14:
   `ViewportType["ECG"] = "ecg"` and `ViewportType["ECG_NEXT"] = "ecgNext"`.
   `BaseRenderingEngine.js:343` maps `[ViewportType.ECG]:
   ViewportType.ECG_NEXT`.
9. `tools/dist/esm/utilities/getCalibratedUnits.js`. `UNIT_MAPPING` at
   16 to 29 includes `4: 'seconds'` and `[-1]: 'mV'`.
   `getCalibratedLengthUnitsAndScale` at 84 to 96: a region with
   `physicalUnitsYDirection === -1` is `calibrationType = 'ECG Region'`
   (line 89), `scale = 1 / physicalDeltaX` (line 87), `scaleY =
   1 / physicalDeltaY` (line 88), `unit` from the mapping (90 to 93).
   `getCalibratedProbeUnitsAndValue` at 110 to 153: per-handle values
   `(index - regionMin - reference) * physicalDelta` (136 to 139),
   `'ECG Region'` when `physicalUnitsYDirection === -1` (line 141),
   units from the mapping (143 to 146).
10. `tools/dist/esm/tools/annotation/ProbeTool.js` 295 to 301: the
    `modality === 'ECG'` branch calls `getCalibratedProbeUnitsAndValue`
    (296 to 298) and takes `calibratedResults.values` and `.units` (299
    to 300). The ECG modality comes from the fake volume's `getImageData`
    (item 4, line 225).
11. `tools/dist/esm/tools/annotation/UltrasoundDirectionalTool.js` 380 to
    407: per-handle `getCalibratedProbeUnitsAndValue`, the two handles'
    units compared and kept (384 to 401), and the rendered text
    `${roundNumber(dist)} ${units[0]}` per axis (422 to 440). On an ECG
    viewport under the synthesized ECG region this is a time difference in
    seconds and a value difference in mV.
12. `core/dist/esm/RenderingEngine/GenericViewport/ECG/ECGViewportTypes.d.ts`
    27 to 33 name `lineWidth`, `sweepSpeed`, `amplitudeScale`, `showGrid`.
    `sweepSpeed` at line 29 is type only: a grep over `core/dist/esm` and
    `tools/dist/esm` this session finds no JavaScript reader of it, so the
    reference has no moving sweep behaviour at all (S5).
13. `metadata/dist/esm/displayset/isEcgInstance.js` lines 1 to 7 list exactly
    five SOP classes: 9.1.1, 9.1.2, 9.1.3, 9.2.1 Hemodynamic and 9.3.1
    Cardiac EP, and `isEcgInstance` at lines 8 to 10 keys on
    `instance.SOPClassUID`. `defaultDisplaySetSplitRules.js` lines 13 to 18
    route an `isEcgInstance` match to `viewportTypes: ['ecg']`, and
    `createDisplaySetFromGroup.js` line 67 gates the non-image display set
    on `isEcgInstance(first)`. This is the SOP class check, and it is the
    admission list D1 adopts.

The floor, by name. At the floor, what cornerstone 5.8.2 does on ECG and
this story builds: the five-class admission of isEcgInstance.js 1 to 7
routed by defaultDisplaySetSplitRules.js 13 to 18, the raw first-group
signed 16 draw with time from the sampling frequency and labels from the
channel code meanings (ecgFromInstance.js 108 and 119, ECGUtilities.js 24
to 26), the lane baseline stroke and polyline with `lineWidth` and
`amplitudeScale` properties (ECGUtilities.js 178 to 205,
ECGViewportTypes.d.ts 27 to 33), the one global `channelScale` over every
channel, so leads keep their relative amplitudes (ECGUtilities.js 63 to
74, 114, 120 to 121, generic ECGViewport.js 55 to 58, D2), the `showGrid`
property (generic ECGViewport.js 47 to 54), the adaptive grid and its
doubling rule (ECGUtilities.js 135 to 177), the 14 px monospace yellow
lane label over a black box (206 to 217), the device-pixel backing (218
to 228), uniform zoom and pan in both axes (generic ECGViewport.js 105 to
125, CanvasECGRenderPath.js 121), the probe readout in calibrated units
(ProbeTool.js 295 to 301, getCalibratedUnits.js 110 to 153) and the
two-point caliper giving a time or a value difference, one axis by
default, `displayBothAxesDistances: false` (UltrasoundDirectionalTool.js
23, the axis pick at 398, the one-axis lines at 434 to 441, both axes only
with that option at 426 to 432, S3, getCalibratedUnits.js 84 to 96), which
Ocelli's both-axes caliper is at or above. Still below the floor, named:
the fake volume `getImageData` (generic ECGViewport.js 191 to 227, not
built here), and cornerstone's silent first-group drop and silent
truncation, replaced here with named refusals. `sweepSpeed` is not below
the floor, it is a declared type field with no behaviour to match (item
12, S5).

The departures this story makes, each measurably better and each named in
the More row: the file's own C.10.9.1.4.2 calibration applied to values,
the readout and the caliper instead of a fixed 0.001 mV per index step,
the readout snapped to the signal sample instead of the pointer's
continuous height (D2), paper-unit grid lines for calibrated channels
instead of raw sample units, drawn per physical quantity group after UCUM
normalisation where cornerstone draws one global horizontal grid over one
global scale (ECGUtilities.js 152 to 157), the scale shared within a
quantity group from the group's union range, per group only across
quantities (round 4 DF1 and SM1), the label order Channel Label,
then Code Meaning, then `Channel N` (ECGUtilities.js 24 to 26, S7), a
line width in device pixels where cornerstone's is world units
(ECGUtilities.js 191 under CanvasECGRenderPath.js 121), named
refusals instead of silent truncation or an empty draw, lanes and
labels fixed under zoom while both grids follow it (D3), no time grid
when the 0.2 s majors fall under the 8 px floor, and a
per-channel time axis carrying the file's own skew and offset.

## What the specification does not cover

Every decision in this list is made by this plan. The list is not empty and
is not allowed to look empty.

1. **The reader's limits.** C.10.9 bounds nothing. This plan names
   `WAVEFORM_MAX_SAMPLES`, the total samples in the record,
   `channels * samples`, at most 4_194_304. At 4 bytes per sample the
   record is about 16 MiB plus a header of at most 64 KiB, far under
   `MAX_BULK_BYTES`, 64 MiB (`crates/ocelli-wasm/src/session.rs:23`, read
   this session). The image `MAX_PIXELS` product
   (`examples/folder-viewer/src/preview.rs:138`) is never reused. The header length is at most 65536 bytes, and all length
   arithmetic is checked before any allocation. The 32-bit and 64-bit
   interpretations are refused, not widened to. The implementer measures the
   parse and a full zoom-out draw at the limit and records the measurement in
   the progress note. The constant is a design-plan value, and a change to it
   goes through the plan, not a quiet edit.
2. **Which IOD ranges are enforced.** No IOD content constraint is
   enforced by the display path, neither A.34.4's nor the 12-lead A.34.3
   and ambulatory A.34.5 ones, which are not transcribed here. The
   display path requires a positive finite sampling frequency and
   displays the actual value. Enforcing IOD ranges is conformance work
   and F-260 owns the browser conformance route. A non-conformant but
   displayable ECG draws.
3. **Strictness line.** Refusals are strict exactly where the reader
   produces values: calibration, sample decoding, counts and lengths, the
   sign bit rule and the padding comparison. They are tolerant where only
   a label is produced: no Channel Label falls back to the Channel Source
   Sequence's Code Meaning, then to `Channel N` (S7), and a Channel Source
   Sequence with more than one item uses the first item's Code Meaning.
   Both skews absent is zero skew (S2), not a refusal. Waveform
   Originality (003A,0004) and the Waveform Annotation and Waveform
   Presentation Group sequences are not read. The Waveform Padding Value
   is compared against raw words before the sign rule and before
   calibration (S3), written as NaN, and the header still carries it so a
   later story can name the gaps.
4. **The calibration formula.** The standard gives the sensitivity
   multiplication and the correction multiplication in two sentences and
   defines the baseline as an offset, but never writes the combined
   formula. This plan combines them as `calibrated = stored *
   sensitivity * correction + baseline`, the baseline applied after both
   multipliers and never multiplied by them. The independent cross-check
   is pydicom 3.0.2 `pydicom/waveforms/numpy_handler.py`,
   `multiplex_array` (line 144), whose calibration line (line 214) is
   `arr[..., jj] = arr[..., jj] * sensitivity * correction + baseline`.
   pydicom defaults a missing baseline to 0.0, a missing sensitivity to
   1.0 and a missing correction to 1.0 through `ch.get(...)` at 211 to
   213. This reader refuses instead, because a guessed correction turns a
   malformed calibration into a plausible trace.
5. **The calibrated sample type and the wire format.** The HLD
   specifies frames, not signals. This plan defines the `WFM1` record
   below, little endian, produced once by Rust and read once by the shell
   or the render worker. The JSON header is padded with spaces to a
   multiple of 4 so the sample block is 4-byte aligned, because a
   `Float32Array` view requires a 4-byte aligned offset. `parseCount` is
   omitted on the local route and carried only on a remote route record,
   where it means what F-202's record field means. The per-channel unit is
   the UCUM code value, one form everywhere.
6. **Where the draw lives.** One shared TypeScript module in
   `packages/core/src/waveform.ts`, imported by the page for the local
   route and by the render worker for the remote route, because the
   worker may import only `/lib/ocelli-core/` leaves and a second draw
   implementation would be a second copy of the presentation arithmetic.
   The module is exported from `packages/core/src/index.ts` so
   `LIBRARY_FILES`' closure test stays true (`serve.rs:776`).
7. **The view state and the controls.** One `WaveformView` of
   `timeStart`, `timeSpan`, `amplitudeScale`, `amplitudeOffset` and
   `visible`, seconds the one time unit of the view and of every time
   field it carries (S7). Pointer drag pans both axes, the plain wheel
   for uniform zoom, Ctrl plus wheel for time zoom, Shift plus wheel for
   amplitude, a channel checkbox list, a Grid checkbox, a line width
   stepper, a Caliper toggle and a reset button. The wheel anchor is
   the pointer's canvas point, the time under it staying fixed, as
   cornerstone's `setZoom(zoom, canvasPoint)` (generic
   `ECGViewport.js:105` to `:115`). The amplitude anchor is each lane's
   zero line, so a zoom never moves a zero line, and `amplitudeOffset`
   changes by vertical drag only, never by a zoom: the accumulated
   vertical pan in device pixels, positive up, a drag of dy adding -dy
   (S4). The x-pan sign: a drag of dx device pixels right decreases
   `timeStart` by `dx / (deviceWidth / timeSpan)`. The plain wheel maps
   `deltaY` to `2 ** (-deltaY / 400)`, so -400 doubles both scales in
   one step, and Ctrl plus wheel and Shift plus wheel apply the same
   factor to their one axis (S4). The caliper is a two point drag on one
   lane while the toggle is active, ended by Esc or toggling off,
   measuring the lane where the drag started.
8. **The paper grid rule, the time grid and the floor.** The standard
   fixes no device mapping. C.10.9.1.8 says "How the display application
   renders samples at fractional pixel spacing is implementation
   dependent." The amplitude scale follows the floor behaviour under
   round 4's DF1 and SM1 group rules. The group key is the physical
   quantity after UCUM normalisation, by a closed table: the codes
   `uV`, `mV` and `V` form one voltage group, the values converted to
   the group's fixed unit uV by the factors 1, 1000 and 10^6 (1 mV =
   1000 uV, 1 V = 10^6 uV), every other non-empty code forms a group
   keyed by its exact code string, so mm[Hg] is its own pressure group
   in mm[Hg], and a channel whose unit is empty or whose status
   contains UNCALIBRATED is in the one uncalibrated group, in raw
   sample units, whatever its code (round 6 D1), so the header
   example's V1, coded uV with status UNCALIBRATED, is in that group
   and never in the voltage union. Every other channel is grouped by
   the closed table. The table is closed, no other code
   converts, a kPa channel is its own group in kPa. For a channel in
   the uncalibrated group, `readWaveformPoint` and `caliperReadout`
   return no unit, the caliper's `unit` the empty string and the
   readout naming no unit beside the raw value, per AC11's label rule.
   A group's lanes share
   one `pxPerUnit`, fitted from the group's union range in the group's
   fixed unit, the same unit whatever order the channels carry: the
   union is the lowest minimum and the highest
   maximum over every lane's finite samples, zero included, NaN
   excluded, as cornerstone computes its one global range
   (`ECGUtilities.js:63` to `:74`), `pxPerUnit = laneHeightPx /
   (groupRange * 1.25)`, the 1.25 being cornerstone's lane factor
   (`ECGUtilities.js:98` and `:121`), so the group's widest data
   occupies 1/1.25 of the lane height and narrower leads keep their
   relative amplitudes. The floor and the fallback apply to the group
   result in the group's fixed unit, independent of channel order: a
   flat group union falls back
   to `[-1, 1]` and then `groupRange = Math.max(1, groupRange)`
   (`ECGUtilities.js:70` to `:72` and `:114`), where cornerstone
   applies the same two rules to one global range over raw integer
   sample units. The union covers every lane in the group, visible or
   not, which is also cornerstone's behaviour:
   `getDefaultECGValueRange` unions over all channels at
   `setDisplaySets` (generic `ECGViewport.js:57`) and the stored range
   is served unchanged after a visibility toggle
   (`ECGViewportLegacyAdapter.js:7` to `:22`, the toggle changing only
   `visibleChannels`, and `CanvasECGRenderPath.js:104`, the render
   reading `currentCamera.valueRange`), and is unchanged by reset
   (generic `ECGViewport.js:169`). A lane's own range stays `max(0, max) -
   min(0, min)` over finite samples (S8) for that lane's data
   placement, with the S8 flat-lane fallback. `laneHeightPx` is the
   equal split of the device height over the lane count, the same
   equal-split shape as cornerstone's `heightPerChannel`
   (`ECGUtilities.js:120`), which cornerstone computes over the visible
   lane count and uses only to fit its one `channelScale`, while
   cornerstone's drawn item heights are each visible lane's own raw
   range times the scale times 1.25 (`ECGUtilities.js:88` and `:98`),
   so its lanes are proportional where Ocelli's are equal. A voltage
   group draws paper lines at 0.1 mV minor and 0.5 mV major, converted
   into the group's fixed uV unit, and any other group, uncalibrated
   included, draws cornerstone's adaptive rule starting at 100 of the
   group's fixed unit. Cornerstone's floor of 8 is world units
   (`ECGUtilities.js:140` to `:144`). Ocelli's draw is in device space,
   so Ocelli's floor is 8 device pixels, fixed in round 1's D5. The
   view's `amplitudeScale` multiplies the effective pixels per unit, so
   the amplitude grid follows zoom (D3): `paperGridPx(laneHeightPx,
   groupRange, unit, amplitudeScale)` returns the minor and major
   device spacing or null, laid out from the lane's zero line, majors
   every fifth minor (`ECGUtilities.js:145` to `:146`). In that
   signature the `unit` is the group key and the `groupRange` is the
   group's fixed-unit union range, and the `Math.max(1, groupRange)`
   floor and the flat-union `[-1, 1]` fallback apply in the caller's
   group fit, on that range, before the call, so the mV-first wrong
   implementation of AC29 is caught by the browser case reading the
   drawn grid, not by a `paperGridPx` unit test, which receives an
   already fitted range and unit. Minors closer
   than the floor are skipped, majors still draw, and majors below the
   floor leave no horizontal grid. The time grid is one viewport-wide
   pair, 0.04 s minor and 0.2 s major at `deviceWidth / timeSpan` on
   the same 8 px floor, drawn at absolute multiples of the record's
   time origin, `x = (k * 0.2 - timeStart) * deviceWidth / timeSpan`
   for the majors and the `k * 0.04` multiples for the minors (SM4),
   and when the 0.2 s majors fall under the 8 px floor no time grid
   draws (N7), recomputed on every timeSpan zoom (D3). Both grids
   follow zoom while lane positions and labels stay fixed, the
   departure round 2's S4 named against `ecgViewportCamera.js:32` to
   `:37`.
9. **The ECG entry in the series list.** The waveform instance is
   already grouped as a one entry series by `groupSeries`
   (`page.html:2650`). The story makes that entry open the signal surface
   instead of faulting, adds a modality-text thumbnail arm, and gates the
   image painters with a viewport field named `vp.signalDisplayed`. The
   thumbnail is modality text only, from the inspect reply's `modality`
   field (`preview.rs:3511`), no channel count, because cornerstone 5.8.2
   renders no ECG thumbnail: `loadImageToCanvas.js:8` to `:60` has no
   waveform branch and an ECG becomes a plain `BaseDisplaySet`
   (`createDisplaySetFromGroup.js:66` to `:75`) (D5).
10. **The refusal vocabulary.** The `waveform-` code family below, in the
    viewer's stable lowercase hyphenated style.
11. **The remote message names.** `waveform` and `ecg-view`, added to
    F-202's landed message set. The `ecg-view` batch carries the view,
    an optional caliper and an optional readout request, and the reply
    rides the next batch, all plain object fields of `ecg-view` (S4).
12. **No performance claim.** No waveform timing is published by this
    story, and no bench subject is registered until Open question 2 is
    answered. The S1 limit measurement is a progress-note observation, not
    a published number.

## Problem and reproducer

Source tree `0f6e4558`. Put a synthetic General ECG Waveform Storage file
(SS, 16-bit, one multiplex group) in a folder and open the folder in the
viewer. `readFolder` (`page.html:2558`) posts every file, `groupSeries`
(`page.html:2650`) builds a one entry series for it because `drawable`
(`page.html:2947`) is false and non-drawable files still get one image
slot, and selecting it routes through `showIndex` (`page.html:3047`) to
`requestGrey`, whose `preview_frame` (`preview.rs:418`) calls
`frame_parts` (`preview.rs:846`), refusing at `required_u16(object, ROWS)`
(`preview.rs:851`). The cell shows a fault. There is no waveform code
anywhere in the shipped crates, packages or example:

```bash
grep -rn "waveform" --include="*.rs" crates/ examples/ packages/
```

The only waveform references in the repository are the KOS writer's
WAVEFORM item type (`docs/lld/key-object.md` line 6 and
`packages/core/src/tid2010.ts` 172 to 199), a reference in a document, not
a reader.

Expected observation after this story: the folder shows the ECG series with
an ECG thumbnail, selecting it draws real channel traces in the same
viewport cell with labels and declared units, the readout names channel,
time and calibrated value, the caliper gives a time and a value
difference, the controls change the traces, and a remote ECG instance
draws through the worker with the samples never reaching the page.

## Scope, API and compatibility

### In scope

1. **The bounded waveform reader.** A new module
   `crates/ocelli-dicom/src/waveform.rs` with

   ```text
   pub fn read_waveform(object: &DefaultDicomObject) -> Result<Waveform, WaveformError>
   pub fn is_waveform_storage(sop_class_uid: &str) -> bool
   ```

   `is_waveform_storage` is the tree's reviewed sixteen class set,
   transcribed from `packages/core/src/tid2010.ts` lines 176 to 191 with
   a comment naming that file and range as the source of record. The
   Ultrasound Waveform class 601.5 is not in the reviewed set, so such an
   instance is not offered the waveform route at all and takes the
   existing non-drawable route.

   `read_waveform` refuses before it reads values:

   - the SOP class is not one of the five classes cornerstone's
     `isEcgInstance` admits, 9.1.1, 9.1.2, 9.1.3, 9.2.1 and 9.3.1 (D1):
     `waveform-class`, with the class in the message. The other eleven
     reviewed classes, respiratory, audio, EMG and the rest, refuse by name.
   - zero or more than one Waveform Sequence item: `waveform-groups`.
   - anything but `SS` with `Waveform Bits Allocated` 16, including `SB`,
     `US` and `SS` with bits allocated 8:
     `waveform-interpretation`.
   - a Channel Definition Sequence whose item count is not `Number of
     Waveform Channels`: `waveform-channels`.
   - a Waveform Data length not exactly `2 * channels * samples`:
     `waveform-truncated` when shorter, `waveform-extra` when longer.
   - counts absent, zero or over the limits: `waveform-count` and
     `waveform-too-large`, the limit being `WAVEFORM_MAX_SAMPLES` on the
     total `channels * samples`.
   - a missing, non-positive or non-finite Sampling Frequency parsed from
     its DS text: `waveform-frequency`.
   - a Waveform Bits Stored per channel outside `1 ..= 16`, including 0 and
     17: `waveform-bits-stored`.
   - a sample whose bits above `Waveform Bits Stored - 1` are not the
     sign extension of the value: `waveform-sign-bits`. For a 12-bit
     channel the conformant words are 0x0000 to 0x07FF and 0xF800 to
     0xFFFF, and a word like 0x1FFF or 0xFFF refuses. A raw word equal to
     the Waveform Padding Value is compared first and exempt (S3). The
     refusal is per record, before any draw, because a masked value is a
     plausible wrong trace.
   - a calibration that is incomplete: `waveform-calibration`. Channel
     Sensitivity present requires the Channel Sensitivity Units Sequence
     with a Code Value, the Correction Factor and the Channel Baseline,
     all per the C.10.9 table. A non-finite sensitivity, correction or
     baseline refuses the same way. There is no quiet 0.0.
   - both Channel Time Skew and Channel Sample Skew present:
     `waveform-skew`. Both absent is zero skew (S2), not a refusal.
   - Waveform Data with VR OB and `Waveform Bits Allocated` 16 under a
     big-endian transfer syntax: `waveform-vr`, because PS3.5 6.2 defines
     OB as an octet-stream insensitive to byte ordering, so the word order
     of 16-bit samples in a big-endian data set is undefined by the
     standard.

   The reader does not swap bytes (S1). dicom-rs decodes Waveform Data
   with VR OW to native `u16` in the syntax's order: `dicom-parser`
   0.10.0 `src/stateful/decode.rs` dispatches `VR::US | VR::OW` to
   `read_value_us` at lines 1009 and 1054, defined at line 781, and the
   `dicom-encoding` 0.10.0 basic decoder reads into native order per the
   syntax's endianness. The tree's own native path already relies on this
   (`preview.rs` 1999 to 2010, `PrimitiveValue::U16(words)` with
   `native_order_matches` at 1926 to 1933). The reader takes the `U16`
   values and applies no swap. OB coded 16-bit data under a
   little-endian syntax arrives as `U8` bytes, is byte identical to OW
   there, and reads as little-endian words. Under the big-endian syntax
   it refuses `waveform-vr` above.

   The deinterleave follows C.10.9.1.7 literally, channel fastest, with the
   sign extension of a narrower `Waveform Bits Stored` done by mask and
   arithmetic shift, after the padding comparison and the sign bit check
   above. The calibration follows the combined formula of "What the
   specification does not cover" item 4, `stored * sensitivity *
   correction + baseline`, applied once, in `f64`, narrowed once to `f32`
   in the record. Before narrowing, require each non-padding result to be
   finite and within the finite f32 range. Otherwise refuse the whole record
   as `waveform-calibration`, releasing staged remote state and preserving
   the previously displayed signal. NaN is reserved exclusively for padding.
   Underflow to a finite zero follows f32 rounding and is not a refusal.
   Compute `samples / fs`, every skew conversion, offset sum and final sample
   time in f64 and require finite results. Require a strictly positive finite
   duration and a strictly positive representable sample interval. Refuse
   an unusable time axis as `waveform-frequency` or `waveform-skew` according
   to the offending input. The shared JS record reader validates these
   invariants too before constructing a drawable signal. Its parser tests
   plant a non-padding Infinity sample, non-finite header time, overflowing
   final sample time and zero/non-finite sample interval in otherwise valid
   WFM1 records, asserting the corresponding named refusal. A padding NaN
   with its raw-word evidence is the positive control, followed by a valid
   record retry. Native reader checks do not substitute for these tests.
   A channel with no sensitivity is carried raw, with an
   empty unit. A channel whose status contains UNCALIBRATED is carried raw
   even when a calibration is present, per the ruling on Channel Status,
   and the status rides the header.

   The Waveform Padding Value, when present, is compared against each
   channel's raw word before the sign rule and before calibration (S3),
   and an equal word is written as NaN in the calibrated vector, per
   C.10.9.1.6. A fixture uses a padding word that is not a sign-extended
   form of its own Bits Stored and is not `0x0FFF` (S2), so the exemption
   is observable. The per-channel time offset is `sample_skew / fs` or
   `time_skew`, plus `Channel Offset`. Both skews absent is zero (S2). A
   required element that is absent refuses under the code of the check
   that would have read it, except the skews above.

2. **The `WFM1` record.** One little-endian layout, produced by the native
   server and by the decode build, read by the shared module.

   ```text
   [0..4)    u32 magic 0x314D4657, "WFM1"
   [4..8)    u32 header_length, the padded length
   [8..8+header_length)  header JSON, UTF-8, at most 65536 bytes, padded
                          with spaces (0x20) to a multiple of 4
   [8+header_length..)   f32 calibrated samples, channel-major, the offset
                          8 + header_length is a multiple of 4
   ```

   The header JSON is one object.

   ```json
   {
     "samplingFrequency": 500.0,
     "samples": 5000,
     "multiplexGroupLabel": "ECG",
     "sampleInterpretation": "SS",
     "bitsAllocated": 16,
     "displayScaleMmPerS": null,
     "paddingValue": null,
     "channels": [
       { "label": "II", "unit": "uV", "timeOffsetSeconds": 0.0, "status": null },
       { "label": "V1", "unit": "uV", "timeOffsetSeconds": 0.025, "status": "UNCALIBRATED" }
     ]
   }
   ```

   `parseCount` is absent from a local route record, carried only by a
   record the decode build writes, where it means what F-202's 76-byte
   record field means (`F-202-design.md` 1208 to 1210, read this
   session): bounded parses run for this staged instance, 1 from the
   stage-time parse, incremented inside the single parse helper and never
   assigned, and the parser treats it as optional. `displayScaleMmPerS`
   is null when the file does not name one, carried in the header and not
   applied by this story's draw, which fits the full duration (D3).
   `unit` is the UCUM code value, the one form the header carries and
   the lane label, the readout and the caliper name for a calibrated
   channel, a channel in item 8's uncalibrated group naming no unit.
   `status` is the
   channel's (003A,0205) values joined with a backslash, or null when
   absent.

3. **The shared draw and readout module.** A new
   `packages/core/src/waveform.ts`, exported from
   `packages/core/src/index.ts`, so `LIBRARY_FILES`' closure test
   (`serve.rs:776`) stays true.

   ```ts
   export function parseWaveformRecord(record: ArrayBuffer):
     { header: WaveformHeader, samples: Float32Array }
   export interface WaveformView { timeStart: number, timeSpan: number,
     amplitudeScale: number, amplitudeOffset: number, visible: boolean[] }
   export function defaultWaveformView(header: WaveformHeader): WaveformView
   export function drawWaveform(ctx, samples, header, view,
     deviceWidth, deviceHeight): boolean
   export function readWaveformPoint(samples, header, view, x, y,
     deviceWidth, deviceHeight): { channel: number, timeSeconds: number,
     value: number } | null
   export function caliperReadout(samples, header, view, p0, p1,
     deviceWidth, deviceHeight): { channel: number, deltaSeconds: number,
     deltaValue: number, unit: string } | null
   export function columnExtremes(samples, startIndex, endIndex):
     [number, number]
   export function paperGridPx(laneHeightPx, groupRange, unit,
     amplitudeScale): { minorPx: number | null, majorPx: number | null }
   export function timeGridPx(deviceWidthPx, timeSpanSeconds):
     { minorPx: number | null, majorPx: number | null }
   ```

   `parseWaveformRecord` checks the magic, the header length bound, that
   `8 + header_length` is a multiple of 4 (`waveform-record` on any
   failure), and that `samples` and the channel count agree with the data
   length, before any typed array is built.

   The draw adopts the measured cornerstone presentation: the 5 unit
   channel spacing and 1.25 lane factor of the lane stacking
   (ECGUtilities.js 93 to 109), the one-scale fit of
   computeECGRenderMetrics (110 to 134) shared within a quantity group
   per item 8 (round 4 DF1 and SM1), the grid colours (5 to 12), the
   device-pixel backing
   (218 to 228), the lane baseline stroke, the polyline x and y rules
   with `amplitudeScale`, and the 14 px monospace yellow lane label over
   a black box, suffixed with the UCUM code in parentheses when the
   channel is calibrated (AC11), and the status in parentheses when it
   carries INVALID, DISCONNECTED
   or UNCALIBRATED.

   The default window is the full-duration fit, as cornerstone's (D3):
   `ECGUtilities.js` 112 to 125 computes `ecgWidth` from `windowMs` and
   the 150 world units per second and maps it to the canvas with
   `worldToCanvasRatio`, so the 150 cancels and the default view is the
   whole recording. `defaultWaveformView` returns `timeStart =
   min_c(offset_c)` and `timeSpan = max_c(offset_c) + samples / fs -
   min_c(offset_c)` (N8): with all offsets zero, `timeStart` 0 and
   `timeSpan` `samples / fs`, the duration `setDisplaySets` computes
   (generic ECGViewport.js line 46). `displayScaleMmPerS` is carried and
   not applied by the draw (D3). There is no `pixelsPerMm` device
   query.

   The horizontal amplitude grid is not-covered item 8's rule: one
   `pxPerUnit` shared by the lanes of a quantity group, fitted from the
   group's union range in the group's fixed unit, times the view's
   `amplitudeScale`, paper lines at 0.1 mV minor and 0.5 mV major for a
   voltage group, and cornerstone's adaptive 100-unit rule for any
   other group, on the 8 device
   pixel floor. In `paperGridPx(laneHeightPx, groupRange, unit,
   amplitudeScale)` the `unit` is the group key and the `groupRange` is
   the group's fixed-unit union range, and the `Math.max(1,
   groupRange)` floor and the flat-union `[-1, 1]` fallback apply in
   the caller's group fit before the call (item 8), so the mV-first
   wrong implementation is caught by the browser case, not by the
   `paperGridPx` unit test. `paperGridPx` returns the minor and major device spacing
   or null, and the draw lays the lines out from the lane's zero line,
   majors every fifth minor as cornerstone's ratio
   (ECGUtilities.js 145 to 146). The time grid is
   `timeGridPx(deviceWidthPx, timeSpanSeconds)`, 0.04 s minor and 0.2 s
   major at `deviceWidth / timeSpan` on the same 8 px floor, recomputed on
   every timeSpan zoom (D3).

   The per-channel `timeOffsetSeconds` shifts that channel's trace in x.
   `readWaveformPoint` snaps to the trace sample nearest the pointer's
   time (D2): `index = round((t - channelOffset) * fs)`, clamped to
   `0 ..= samples - 1`, and returns that sample's own time
   `channelOffset + index / fs` and its calibrated value. This is the
   named departure from cornerstone's probe, which reads the pointer's
   continuous y (`ECGResolvedView.js` 31 to 32 through the synthesized
   region of `ecgFromInstance.js` 202 and 211 and
   `getCalibratedUnits.js` 136 to 139), the pointer height rather than
   the signal. A sample that is NaN breaks the drawn path: the draw ends
   the current subpath at the last finite sample and starts a new subpath
   at the next finite one, and `readWaveformPoint` returns null at a NaN
   sample, which the page's readout renders as "no sample". The caliper's
   two endpoints snap the same way and its deltas are absolute,
   `|t1 - t0|` and `|v1 - v0|`, as cornerstone's per-axis `Math.abs`
   differences are (`UltrasoundDirectionalTool.js` 427 to 438). The
   caliper returns null when either endpoint lands on a NaN sample.

   Decimation: when the drawn window holds more samples than twice the
   device width, each device column's path visits that column's minimum
   and maximum samples, `columnExtremes` returning the two indexes for
   one column, so a full zoom-out strokes two points per column instead
   of every sample. Columns are 0-based from the window's left edge,
   visited in ascending sample index order (N4), and a column with one
   sample visits it. The draw allocates nothing, it iterates the held
   `Float32Array` and strokes native paths.

   The page reaches this module through the existing `@ocelli/core`
   import map, dynamically, the way the region window loads the library
   (`page.html:1381` to `:1383` and `import("@ocelli/core")` at
   `page.html:4902`). The render worker imports the leaf
   `/lib/ocelli-core/waveform.js` directly, as F-202's workers import
   `bulk.js`.

4. **The local route.** A new `examples/folder-viewer/src/waveform.rs`
   beside `value.rs` (value.rs exists and waveform.rs does not,
   `ls examples/folder-viewer/src`, re-run
   this session) with a `POST /waveform` handler registered in
   `serve.rs`'s route table (`serve.rs:545` to `:597`), charged through
   `BodyCharge` and inflight exactly like the other POST routes
   (`serve.rs:89` and the `retire_request_body` pattern). It mirrors
   `preview_route`'s held id model (`serve.rs:911` to `:923`): a file id
   and a body together answer 400, a held `X-Ocelli-File` id serves the
   held file's record through a `waveform_held` path without re-posting
   bytes, and a body is parsed directly. The reply is the `WFM1` record
   from `read_waveform` under the limits, or a refusal with
   `X-Ocelli-Error: waveform-{code}`. The inspect reply gains a
   `"waveform": true` field for a file whose SOP class is in
   `is_waveform_storage` (built at `preview.rs:3267` `inspect_json`, the
   `sopClassUid` field at `preview.rs:3530`).

5. **The page's local ECG path.** `showIndex` (`page.html:3047`) routes
   to the waveform path when the image's `info.waveform` is true. The
   page fetches `/waveform`, parses the record with the shared module,
   stores `{ record, view }` on the viewport record, and draws it on the
   viewport's own 2D context. New page pieces, all named.

   - A boolean viewport field `vp.signalDisplayed`, added to
     `blankViewport` (`page.html:1428`) as false, set when a waveform
     draw commits, cleared when the viewport shows an image again. While
     true, the image painters return early at their entries, the same
     mechanism F-202's `vp.remoteDisplayed` uses: `applyGrey`
     (`page.html:3188`), `scheduleLive` (`page.html:5069`) and
     `paintTiles` (`page.html:3919`) return before any write, and
     `pointReadout` (`page.html:5479`) computes the waveform readout
     instead of the image cross when the active viewport has the field.
   - An `#ecg-controls` block, hidden unless the active viewport has the
     field: the channel checkboxes built from the record's channel
     labels, a Grid checkbox, a line width stepper, a Caliper toggle, and
     amplitude minus, plus and reset buttons. The caliper's
     `deltaSeconds` and `deltaValue` with their unit are written to a
     readout element in the block while a caliper is drawn.
   - Pointer drag pans both axes, the plain wheel zooms uniformly, Ctrl
     plus wheel zooms time, Shift plus wheel scales amplitude, each
     batched per animation frame into one view update, never one per
     event.
   - The image controls refuse while the field is true, one named
     sentence each on the status line: window level drag, presets, window
     list, invert, reset, rotate, flip, one to one, cine, measure, region
     window, marks and annotations, "Not available on a waveform." A
     refused `/waveform` load writes its code into the cell's fault
     element, the image route's own failure model. The zoom label and the
     corners are written by no painter while the field is true.
   - `paintThumb` (`page.html:2761`) gains an arm for a series whose first
     info has `waveform` true, drawing the modality text from the inspect
     reply's `modality` field (`preview.rs:3511`) on the thumbnail canvas,
     no server request, no channel count (D5).

6. **The remote route, which waits on F-202's landing.** The decode
   build gains `crates/ocelli-wasm/src/remote_waveform.rs` beside F-202's
   `remote.rs`, under the existing `decode-worker` feature, with

   ```text
   waveform_staged(study, series, instance) -> Result<u32, String>
   waveform_ptr() -> u32
   ```

   following the pattern of F-202's `decode_staged` and `sample_ptr`
   (F-202 Scope item 1's export block, read this session at
   `.claude/plans/F-202-design.md` lines 1088 to 1099). The exact state,
   per the ruling:

   - **Stage keeps the record, not the object.** F-202's `stage_body`
     gains one reviewed branch: when the staged instance's SOP class is
     in `is_waveform_storage`, it runs `read_waveform` once at stage
     time and serialises the `WFM1` record into a pre-sized buffer the
     stage keeps, dropping the `ParsedDicom` at the end of the branch
     exactly as the image branch does. Keeping the object would hold the
     whole dataset in the decode worker's linear memory for the display's
     life, and a per-display re-read would be the re-parse F-202's AC24
     refuses. A waveform instance has neither `Columns` nor `Rows`, so
     F-202's approved image sample pre-size would refuse before any
     display could exist, which is why the branch exists. The branch
     releases the staged body and boundary once the record is built (S5),
     the lifecycle `release_body` gives the image route
     (`F-202-design.md:1094` to `:1096`), and the decode slot's ticket
     rule (`:1140`) is modified for this branch, with `:1153` to `:1155`
     the kept-instance state it reconciles with: `alloc` returns 0 while
     a waveform record is kept, `release_body` drops the record, the UID
     triple and the kind and returns 1, a second call returns 0, after
     which `alloc` returns a nonzero address and `waveform_staged`
     refuses `waveform-none`, and a refused re-stage leaves no body
     staged. A reader refusal refuses
     `stage_body` with the reader's code, releases the body and keeps
     nothing, so the next `alloc` is nonzero (round 5 N5). AC22 asserts
     the body is freed and both call results.
   - **The buffer bound.** The record buffer is checked against
     `MAX_BULK_BYTES` (`crates/ocelli-wasm/src/session.rs:23`, 64 MiB,
     read this session) with the image pre-size's pattern, and
     `WAVEFORM_MAX_SAMPLES` keeps every admissible record far below it,
     about 16 MiB plus a header. A record that does not fit is refused
     `waveform-too-large` and nothing is kept.
   - **Who chooses, and the re-check.** The decode worker chooses: the
     stage branch records the instance's kind, image or waveform, from
     the SOP class it parsed at stage time, and a display request calls
     `waveform_staged` or `decode_staged` from that kind. The page never
     chooses the route. `waveform_staged` re-checks the kept UID triple,
     refuses `waveform-none` when the kind is not waveform or nothing is
     staged, and returns the kept record's
     length. It has no reader-code arm: the reader runs once at stage
     time, and a refused stage keeps nothing (round 5 N5).
     `waveform_ptr` returns the record's address, copied out
     with `exportDecodedFrame` (`packages/core/src/bulk.ts:401`).
     `parseCount` is 1 from the stage parse, and a re-stage is refused
     as a duplicate rather than re-parsed.

   The decode worker posts one `waveform` message to the render worker
   over the existing `MessageChannel`, the record `ArrayBuffer`
   transferred once, exactly like a section 24 frame. The render worker
   parses it with the shared module, holds it for the display's life, and
   draws it on the remote canvas with `drawWaveform`.

   **The canvas 2D context while a waveform shows.** The canvas was bound
   once per spawn by `bindCpuCanvas`
   (`crates/ocelli-wasm/src/canvas.rs:818` to `:835`, read this session)
   and `retain_publication` (`canvas.rs:996` to `:1021`) holds the
   Publication, which owns the same 2D context object the canvas returns.
   The worker keeps its own reference to the canvas it passed to
   `bindCpuCanvas`, so it draws the ECG and re-gets the context without
   rebinding. While an ECG shows, a worker flag suppresses every
   `publishCpu*` call, because `publish_after` returns without blitting
   when the stage writes nothing (`canvas.rs:901` to `:907`) and CpuRaster
   reports wrote=false for a settled, uninvalidated frame
   (`crates/ocelli-render/src/cpu.rs:70` to `:72` and `:555` to `:557`),
   so a blit would paint the image over the traces. Returning to the
   same settled image needs no new export (D1): the commit-path mechanism
   of round 3's D1, `commit_current_frame` (`session.rs:304`, call at
   `:328`), `show_resident` (`:461`, `:512`) and every applied command,
   already bumps the CPU raster, and F-202's one routing path commits
   before it publishes (`F-202-design.md:1768`). On ECG to image the
   worker clears the flag and the next commit and publish blit the image
   over the traces: `blit_retained` (`canvas.rs:1090` to `:1103`) writes
   the full retained `ImageData` with `put_image_data` at 0, 0, replacing
   the whole canvas rect. "Does not call bindCpuCanvas for a waveform
   display" means the spawn binding is reused, not that the canvas is
   unbound.

   **Resize while an ECG shows.** `resizeCpuCanvas` assigns the canvas
   width and height on an extent change, which clears the bitmap
   (`canvas.rs` 858 to 861). The worker's resize handler redraws the ECG
   from its held record when the flag is up, so a resize never blanks a
   displayed signal. An unchanged extent returns before touching the
   bitmap (`canvas.rs` 855 to 857).

   The page sends `ecg-view` batches per animation frame, carrying the
   view, an optional caliper and an optional readout request as plain
   object fields with no transfer list, and the worker answers with the
   readout and caliper as plain object fields of the next batch, no
   separate message name (S4), inside HLD section 26's per-frame batch
   discipline. There is no per-event readout message and no samples
   reach the page on this route. The page's remote ECG display rides
   F-202's `vp.remoteDisplayed` field, `showRemoteFrame`, `remoteRelease`
   (`page.html:1551`) and `#remote-state` (`page.html:766`), with the
   ECG refusals written to `#remote-state` as F-202's table does.

### Explicit non-goals

- No second or later multiplex group. One group is supported, more are
  refused by name, never falling back to the first.
- No `SB`, `US`, `MB`, `AB`, `SL`, `UL`, `SV` or `UV` interpretation.
  SS 16-bit only, refused by name otherwise. The 32-bit ECG class
  (`.9.1.4`) refuses `waveform-class` per AC14.
- No Waveform Annotation display, no presentation groups, no channel
  position or display shading, no rhythm or interval measurement, no
  filtering, no audio playback, no live monitoring.
- No fake volume `getImageData`, named below the floor. `sweepSpeed` is
  not a mode to build or refuse: a declared type field no JavaScript in
  the pinned tree reads (S5).
- No new corpus row, no oracle comparison. The oracle's reference half
  has no ECG half, so the arithmetic evidence is hand-computed fixtures.
- No IOD range enforcement, no conformance claim. F-260 owns conformance.
- No `@ocelli/core` waveform *reader* public API beyond the draw and
  readout module. The reader is a Rust crate module and the routes are
  the example's.
- No new deviation, no tolerance change, no `unsafe`, no `wasm-bindgen`
  outside `ocelli-wasm`.

### Compatibility

All existing local routes, suites and status texts are unchanged. The
inspect reply gains one boolean field, which no existing consumer reads.
`LIBRARY_FILES` gains one name through the index closure, which its own
test derives. There is no Rust change in the render build and no render
budget movement is expected (D1, S6). The decode module's size budget is
re-baselined once, raw and gzip, through the decode accept path F-202
adds to `scripts/pin_and_size_check.py` (the script documents
`--accept-size` at its line 72), with the recorded cause. The
implementer runs `gate wasm` as part of the profile.
`Cargo.lock` gains no new package.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `readFolder` series list, `page.html:2650` | The inspect reply's `waveform` flag (`preview.rs:3530`) | One series per waveform instance, `drawable` unchanged | The ECG appears in the list with an ECG thumbnail arm in `paintThumb` (`page.html:2761`) |
| `showIndex` on a waveform image, `page.html:3047` | `POST /waveform` to the new route in `serve.rs:545` to `:597`, charged and held id aware | One request per selection, generation guarded like `requestGrey` | The `WFM1` record, or a named refusal in the cell's fault element |
| The local ECG viewport | `packages/core/src/waveform.ts` `drawWaveform` | `vp.signalDisplayed` gates the image painters, `#ecg-controls` visible | Traces, grid, lane labels with units and status on the viewport canvas |
| The local readout, `pointReadout` `page.html:5479` | `readWaveformPoint` in the same module | One owner of the view transform and the units | Channel, absolute time in seconds including the channel offset, calibrated value with its UCUM code, a channel in item 8's uncalibrated group showing its raw value with no unit |
| The local caliper | `caliperReadout` in the same module | The lane where the drag started owns the unit | Delta seconds and delta value in that channel's unit, the unit empty for item 8's uncalibrated group |
| The decode worker, after F-202 | `waveform_staged` and `waveform_ptr` in `crates/ocelli-wasm/src/remote_waveform.rs`, chosen by the stage kind | The kept stage time record, the UID triple re-checked, no re-parse, the buffer bounded against `MAX_BULK_BYTES` | One `waveform` message, the record transferred once |
| The render worker, after F-202 | `parseWaveformRecord` and `drawWaveform` from `/lib/ocelli-core/waveform.js` | The worker's own reference to the spawn bound canvas, `publishCpu*` suppressed while an ECG shows, `ecg-view` batches per animation frame | Traces on the remote canvas, readout and caliper replies as plain `ecg-view` object fields with no transfer |
| The KOS document route | Unchanged `readKeyObjects` | A WAVEFORM item stays a reference, never a draw | Unchanged |
| Existing image routes | Unchanged native handlers | `vp.signalDisplayed` false | Unchanged pixels, suites and status |

Ownership recorded once here. Units: the stored sample is unitless, the
calibrated value is in the channel's UCUM code, the time axis is seconds
with the channel's own offset. Rounding: the only narrowing is the
reader's one `f64` to `f32` conversion, and the draw uses the device
transform's own rounding. Selection: the visibility array and view are
per viewport record, one owner per route. State: the page owns intents
and generations, the workers their instances after F-202.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Local series list, ECG entry | Select | One `/waveform` request, record parsed, `vp.signalDisplayed` set, traces drawn | A refusal shows the named code in the cell's fault element, the image route's own failure model, no partial record |
| Local ECG shown | Channel toggle, pan, zoom, amplitude, Grid, width or caliper input | One batched view update per animation frame, redraw from the held record | No request is issued, no allocation in the redraw |
| Local ECG shown | Show an image in the same viewport | The field clears, the image painters resume, the record is dropped | The image draws from its own route, no ECG label survives |
| Remote staged ECG, after F-202 | Display chosen | The stage kind names the route, `waveform_staged` from the kept record, one transferred record, worker draw | `waveform-none` from `waveform_staged` with nothing staged, the stage-time reader code or `waveform-too-large` on `#remote-state`, the previous frame or local image stays |
| Remote ECG shown | `ecg-view` batch | The render worker, per display, draws from its held record on the spawn bound context and sets its suppress flag at the first draw | One redraw per batch, a superseded batch discards its result, a failed draw leaves the last drawn traces |
| Remote ECG shown, then an image display | The worker clears the suppress flag, the display commits and publishes | The commit path bumps the CPU raster (`session.rs:328` and `:512`, `cpu.rs:266` to `:271`) and `blit_retained` writes the full retained ImageData, replacing the canvas | No trace survives, no extra clearing step, the binding is untouched |
| Remote ECG shown | `resizeCpuCanvas` with a changed extent | The bitmap is cleared (`canvas.rs` 858 to 861) and the worker redraws the ECG from its held record | An unchanged extent returns before touching the bitmap (`canvas.rs` 855 to 857) |
| Any route | Source switch or release during a pending load | The pending reply is discarded, the record dropped, the surface state freed | A late reply publishes nothing |
| Any route | Duplicate release | The second release changes nothing | The surface and the field are already clear |

Invariants that span consumers. The stored samples never leave Rust on
the remote route, the record crosses decode to render exactly once, and
the page never holds it there. The calibration exists exactly once, in
`ocelli-dicom`, and the draw, the readout and the caliper consume its
output, so a readout value and a drawn point come from the same vector.
The view transform exists once per route, in the shared module's mapping.
The refusal and failure model of each route is the one its state rows name.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Local `WFM1` record | The `/waveform` route from the posted file or the held id | The file identity and the viewport's load generation | The parsed record stored on `vp` and the first draw committed | A refusal shows the named fault and stores no record, a superseded generation drops the record |
| Local channel checkbox list | The page, from the record's header | Rebuilt per selection | The `#ecg-controls` visibility and children | A second build replaces the first, no listener leaks |
| Local caliper state | The page, while the Caliper toggle is active | The viewport record's view | The endpoints commit with the next batched draw | Esc or a second toggle clears it, a NaN endpoint gives no readout |
| Remote record, after F-202 | The decode worker's pre-sized buffer from the kept stage record | The decode slot's generation | The `waveform` message's transfer accepted by the render worker | A refusal or a trap frees the buffer, a re-stage is refused as a duplicate |
| `vp.signalDisplayed` | The page | The viewport record's field | Set at the first committed draw | Cleared only by showing an image or by release, the painters resume exactly then |
| Both worker instances, after F-202 | The page, per F-202 | F-202's generation counter | The workers' ready replies | A trapped instance is never asked anything, the next display respawns and refetches |

The remote canvas signal state and the render worker's suppress flag are
owned per display by the render worker, recorded in the state transitions
table above, merged there per the round 3 trim. Validation preceding a
return is Scope item 3's parser checks, and the valid draw, refused
request, valid retry sequence is exercised on both routes before and
after settlement, in AC21 and AC22.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Open a folder holding a synthetic General ECG instance, SS 16-bit, one group, three channels. The series list shows it with a thumbnail of the modality text only, no channel count, drawn from the inspect reply already held and requested through no /waveform and no /preview call (D5, SM5), selecting it draws three labelled traces in the same viewer cell, and the status carries no fault | Browser case in the `viewer-browser` suite over the real page and server, reading the viewport canvas and the thumbnail canvas through a scratch copy, asserting non-background device pixels along each channel's lane, at each lane's label position and the modality text on the thumbnail, plus the request log read after the thumbnail draws and before the selection holding no /waveform and no /preview request, plus the Rust route test | A KOS reference, a label panel with no traces, a metadata-only row, the current fault cell counted as display, a black thumbnail with no modality text, a channel count on the thumbnail, or a /waveform or /preview request for the thumbnail, each failing the lane pixel or request assertion | Implementation, then integrated browser |
| AC2 | The reader deinterleaves C.10.9.1.7 literally. Fixture bytes `01 00 02 00 03 00 FF FF FE FF FD FF` for three channels and two samples produce channel vectors `[1, -1]`, `[2, -2]`, `[3, -3]` | Rust fixture in `crates/ocelli-dicom/tests/waveform.rs`, values hand-derived from C.10.9.1.7 before the code, citing the section | A channel-major grouping that produces `[1, 2]` for channel 0, a big-endian word reading that produces `[256, -1]` for channel 0, or a sign lost reading that produces `[1, 65535]` | Implementation |
| AC3 | The reader applies the combined calibration exactly once. Sensitivity `0.001`, correction factor `2.0`, baseline `-1.5`, stored `1000` calibrates to `0.5`, stored `-500` to `-2.5`, and a channel with no sensitivity stays raw | The same fixture file, citing C.10.9.1.4.2's two sentences and the pydicom cross-check. The record carries calibrated values only and no calibration constants, so TypeScript has nothing to calibrate twice | The baseline added to the stored value before scaling, `(1000 + (-1.5)) * 0.002 = 1.997` (N1), the baseline ignored, `2.0`, the sensitivity applied twice, `1000 * 0.001 * 0.001 * 2 - 1.5 = -1.498`, or a second calibration in TypeScript, impossible without raw samples in the record | Implementation |
| AC4 | A narrower `Waveform Bits Stored` is sign extended per C.10.9.1.7. Bits Stored 12 carries the conformant words `0xFFFF`, `0x7FF` and `0xF800`, decoded to `-1`, `2047` and `-2048`, which calibrate under AC3's sensitivity, correction and baseline to `-1.502`, `2.594` and `-5.596`. The inconsistent word `0xFFF`, whose high bits are not the sign extension, refuses `waveform-sign-bits` | Rust fixture citing C.10.9.1.7's sign extension sentence and its note that the rule differs from pixel data | A mask without extension, reading `4095` for the `0xFFFF` sample, or an arithmetic shift of the whole element instead of mask and extend, reading `127` for the `0x7FF` sample (`0x7FF >> 4`), or a tolerant mask of the inconsistent `0xFFF` into a plausible `-1` | Implementation |
| AC5 | The record's word order follows the transfer syntax, decoded by dicom-rs with no reader swap (S1). A big-endian 1.2.840.10008.1.2.2 instance whose Waveform Data is the stream `00 01 00 02 00 03 FF FF FF FE FF FD` (N3) reads channel 0 as `[1, -1]`, channel 1 as `[2, -2]`, channel 2 as `[3, -3]`. An OB coded 16-bit instance under a little-endian syntax reads `[1, -1]` for channel 0. An OB coded 16-bit instance under the big-endian syntax refuses `waveform-vr` | Rust fixtures over synthetic instances built per syntax, citing PS3.5 6.2's OB and OW rows and the decode path of Scope item 1 | A reader that assumes little-endian always, reading the big-endian instance's channel 0 as `[256, -1]`, or a second swap applied to the already decoded `U16` values, reading channel 0 as `[256, -1]` again | Implementation |
| AC6 | `Waveform Data` shorter than `2 * channels * samples` refuses `waveform-truncated` and longer refuses `waveform-extra`, both before allocation, and the refusal shows the named code in the cell's fault element with no record stored | Rust refusal tests plus the browser refusal case reading the fault text | Cornerstone's `Math.min` silent truncation, a zero filled tail, or extras read as extra samples | Implementation, then integrated browser |
| AC7 | Zero items and two items in the Waveform Sequence refuse `waveform-groups` by name. Nothing draws the first group of a two group instance | Rust refusal tests plus the browser case | `groups[0]` selection with a silent drop, the measured cornerstone behaviour | Implementation, then integrated browser |
| AC8 | A missing, non-positive or non-finite Sampling Frequency refuses `waveform-frequency`, a channel definition count mismatch refuses `waveform-channels`, a total over `WAVEFORM_MAX_SAMPLES` refuses `waveform-too-large`, and a zero or absent count refuses `waveform-count`, each before allocation. Also refuse finite positive `fs=1e-320` with two samples because `2/fs` is infinite, and refuse non-finite skew/offset sums before publication. An `SB` or `US` interpretation refuses `waveform-interpretation`, and `SS` with `Waveform Bits Allocated` 8 refuses it too. A `Waveform Bits Stored` of 0 or 17 refuses `waveform-bits-stored` | Rust refusal tests over the synthetic builders, the interpretation and bits rows citing the C.10.9.1.5 table and the Scope item 1 bullets | A guessed 1 Hz default, the cornerstone fallback, the image `MAX_PIXELS` reused as the waveform bound, an unchecked multiply that wraps, or cornerstone's empty-lane draw accepted as support: `convertBuffer` returns `[]` for any non 16-bit SS form (ECGHelpers.js 47 to 48) and the viewport draws empty lanes | Implementation |
| AC9 | A calibration that is incomplete refuses `waveform-calibration`. Sensitivity without the units sequence, sensitivity without the correction factor, sensitivity without the Channel Baseline, a units item without a Code Value, or a non-finite sensitivity, correction or baseline. Also refuse finite calibration inputs whose output cannot remain finite f32: SS 32767, DS sensitivity 1e38, correction 1, baseline 0 gives 3.2767e42 in f64, beyond f32. A nearby finite in-range result succeeds. No case quietly reads 0.0 | Rust refusal tests and remote valid signal, rejected overflowing signal, valid retry, asserting no failed signal replaces the prior canvas and the remote staged handle is released, the baseline-absent case citing the C.10.9 table row that makes Channel Baseline required with sensitivity | pydicom's tolerant `ch.get("ChannelBaseline", 0.0)` default carried into a trace, or a guessed correction of 1.0 turning a malformed calibration into a valid trace | Implementation |
| AC10 | Both `Channel Time Skew` and `Channel Sample Skew` present refuse `waveform-skew`, and a present single one plus `Channel Offset` shifts that channel's time axis. Fixture: fs 500, sample skew 10, channel offset 0.005, so channel 1's sample 0 reads at `0.025` s and draws shifted by `0.025` seconds of x units, channel 0 at `0.0`. A fixture with neither skew element reads zero skew, both channels at `n / 500` (S2) | Rust fixture plus the browser readout read | Skew ignored, the cornerstone behaviour, or the skew applied to the buffer instead of the axis | Implementation, then integrated browser |
| AC11 | Channel labels and units come from the file, in the order Channel Label, then the Channel Source Sequence item's Code Meaning, then `Channel N`, a departure from cornerstone's Code Meaning only (S7, ECGUtilities.js 24 to 26). The lane label carries the channel's UCUM code value in parentheses when the channel is calibrated, and the status in parentheses when it carries INVALID, DISCONNECTED or UNCALIBRATED. Mixed units across channels are carried per channel. Each physical-quantity group, uV and mV one voltage group, shares one scale (item 8) and each lane labels its own unit | Rust fixture over the three fallbacks asserting the record header's label and unit fields, plus the browser case asserting non-background pixels at each lane's label position and the readout's unit text | Device codes shown as raw numbers, `Channel N` always, a unit invented when none is coded, or a single header wide unit overwriting a per channel one | Implementation, then integrated browser |
| AC12 | A sample equal to the Waveform Padding Value is NaN in the record, compared as a raw word before the sign rule and before calibration (S3). Two fixtures, per S2. Fixture one is the padding word only: Bits Stored 12, a Waveform Padding Value word `0x0800`, which is not a sign-extended 12-bit form and is not `0x0FFF`, and stored samples equal to it, per C.10.9.1.6, so the samples are NaN and no `waveform-sign-bits` refusal fires. Fixture two is the same record plus one non-padding inconsistent word `0x1FFF`, which refuses `waveform-sign-bits`. The draw breaks the path at NaN and `readWaveformPoint` returns null, which the readout shows as "no sample" | The two Rust fixtures citing C.10.9.1.6 verbatim, plus a browser case over the gap asserting no path crosses it and the readout text | A reader that calibrates and keeps the padding sample as a value, a draw that strokes straight across the gap, a readout that reports the padding as data, a sign check that runs before the padding comparison and refuses the unextended padding word, or one fixture with the inconsistent word folded into the padding record, where the refusal would mask the NaN | Implementation, then integrated browser |
| AC13 | Channel Status (003A,0205) is read. A channel carrying INVALID, DISCONNECTED or UNCALIBRATED is shown marked, and a channel whose status contains UNCALIBRATED draws raw with the adaptive grid even when a calibration is present, never as calibrated | Rust fixture: status UNCALIBRATED with sensitivity present, asserting the raw vector, the status field and the mark, browser case asserting the marked label and the adaptive grid | A reader that ignores (003A,0205), or one that applies the calibration to an UNCALIBRATED channel | Implementation, then integrated browser |
| AC14 | The display admits exactly the five classes cornerstone's `isEcgInstance` lists (D1): 9.1.1, 9.1.2, 9.1.3, 9.2.1 and 9.3.1. A Respiratory Waveform Storage instance (1.2.840.10008.5.1.4.1.1.9.6.1) and a General 32-bit ECG Waveform Storage instance (1.2.840.10008.5.1.4.1.1.9.1.4, a real class, `tid2010.ts` line 179) are each `is_waveform_storage` true, so the list and thumbnail still offer them, and `read_waveform` refuses `waveform-class` with the class named. All sixteen reviewed classes pass `is_waveform_storage` and 601.5 does not | Rust fixture over the sixteen class UIDs, the five-class admission and the two refusals, plus browser cases reading the fault text for the respiratory and 32-bit ECG files | The KOS set admitted to the display wholesale, or an admission list that is not exactly the five classes, where one missing or one extra class fails the fixture | Implementation, then integrated browser |
| AC15 | The controls work. Channel visibility, pan, uniform zoom, time zoom, amplitude, Grid toggle, line width and reset each change the committed traces, one batched update per animation frame, and the other viewports are untouched. Grid off removes the two grid colours and keeps the trace colour, line width 3 widens the trace stroke to 3 device pixels and leaves the baseline stroke at 2. The line width is device pixels, a departure from cornerstone's world-unit `lineWidth` under its transform (N7) | Browser case driving each control and reading the canvas through a scratch copy | Controls that write state but draw nothing, a Grid toggle that redraws nothing, transforms that accumulate across resets, a width applied to the grid or the baseline instead of the trace, a width scaled by the device ratio twice, or a per event redraw | Integrated browser |
| AC16 | Uniform zoom and pan in both axes, the view carrying seconds as its one time unit (S7). The plain wheel's factor is `2 ** (-deltaY / 400)`, anchored at the pointer's canvas point, so a gesture of -400 at the centre of a device width 600 viewport viewing 0 to 10 s doubles both scales: `timeSpan` 5 s, `timeStart` 2.5 s and `amplitudeScale` 2, with each lane's zero line unmoved, the amplitude anchor (S7). A drag of 60 px right and 20 px up at that view gives `timeStart` 2.0 s, `60 / (600 / 5) = 0.5` s off 2.5, and `amplitudeOffset` +20 device px, positive up, unchanged by the zoom (S4, S7). Lane positions and labels stay fixed under zoom while both grids follow it (D3): the time grid's majors move from every 12 px at 60 px per s to every 24 px at 120 px per s, drawn at the absolute multiples `x = (k * 0.2 - timeStart) * deviceWidth / timeSpan` from the record's time origin, so the 2.6 s major, k = 13, sits at (2.6 - 0) * 60 = 156 px before the zoom and at (2.6 - 2.5) * 120 = 12 px after it (SM4), the 0.04 s minors staying under the 8 px floor in both, and the amplitude paper lines move with `amplitudeScale` per AC29. Lane positions and labels fixed is the departure from cornerstone's single world scale that magnifies lanes and labels too (`ecgViewportCamera.js` 32 to 37) | Browser case driving the wheel and drag and reading the view object and the drawn grid positions through the scratch copy, with the arithmetic shown in the test comment | A zoom that scales only time, a pan that moves only time, a zoom whose time and amplitude factors differ, a zoom that moves a lane zero line, an `amplitudeOffset` changed by a zoom, a grid left at the unzoomed spacing, or a lane label magnified, any of which fails the asserted values. Two separate axis scales by themselves are Ocelli's own design and are not the rejected shape, the rejected shape is one axis not following the gesture | Integrated browser |
| AC17 | The caliper gives absolute time and value differences in the lane's calibrated unit, endpoints snapped to samples (D2). On the AC3 channel with fs 500, dragging from stored 1000 at sample 0 to stored 0 at sample 500 reads deltaSeconds `|0 - 1.0| = 1.0` s and deltaValue `|0.5 - (-1.5)| = 2.0` mV. Cornerstone's caliper beside it shows one axis by default, `displayBothAxesDistances: false` (`UltrasoundDirectionalTool.js` 23) with the axis picked at line 398 and one line rendered at 434 to 441, both axes only with that option at 426 to 432 (S3), and its deltas are absolute too (`UltrasoundDirectionalTool.js` 427 to 438), reading `|1000 - 0| * 0.001 = 1.0` mV under its synthesized fixed region (`ecgFromInstance.js` 202) and the same 1.0 s (`physicalDeltaX = 1/fs`, line 201). Ocelli showing both axes at once is at or above the floor. The 2.0 against 1.0 difference is the file's own calibration applied | Browser case driving the caliper and reading its readout element, hand-computed in the test comment, citing getCalibratedUnits.js 84 to 96 and UltrasoundDirectionalTool.js 427 to 438 | A caliper reporting device pixel distances, raw sample differences, signed deltas, or values from the fixed 0.001 module instead of the file's calibration, any of which fails the 1.0 s and 2.0 assertions | Integrated browser |
| AC18 | Draw decimation. A record with 1000 samples drawn across 100 device columns strokes two points per column, the columns 0-based so column 3 covers samples 30 to 39. A spike of `-9` at sample index 35 inside column 3 is visited, where a stride 10 subsample would visit neither neighbour. `columnExtremes` returns the column's minimum and maximum indexes and the draw visits its two points in ascending index order (N4) | Unit test over `columnExtremes` asserting the minimum and maximum indexes per column, plus a browser case over a counting context wrapper asserting the path command count stays within two per column, that the two points are stroked in ascending index order, and that the spike's pixels are drawn | A stride subsample that misses the peak, a draw that strokes every sample on zoom-out and exceeds the command bound, or a column visit that reverses time order inside the column | Implementation, then integrated browser |
| AC19 | The readout names the channel, the absolute time in seconds including the channel's own offset, and the calibrated value with its UCUM code, snapped to the signal sample nearest the pointer's time, `index = round((t - offset) * fs)` (D2), with `readWaveformPoint`'s x the raw device-pixel coordinate and no half-pixel centre (round 5 N2). The fixture is the AC10 record's channel 1, offset 0.025 s, fs 500, AC3's calibration, stored 1000 at sample 250, stored 0 at 249, and 415 samples, past the 263 the offset-ignoring wrong index needs (S1). A pointer at t = 0.5244 s gives `(0.5244 - 0.025) * 500 = 249.7`, which rounds to 250 and floors to 249, so the readout reports sample 250's value `0.5` at that sample's own time 0.525 s, citing C.10.9.1.4.2. Cornerstone's probe at the same point reads the continuous y and would report the pointer height as a value (`ECGResolvedView.js` 31 to 32, `getCalibratedUnits.js` 136 to 139, `ecgFromInstance.js` 202 and 211), the departure named in Scope item 3. The same numbers are what ProbeTool's ECG branch presents on cornerstone's side (ProbeTool.js 295 to 301) | Browser case stating the view and the driven x: device width 600 px, the record's default view `timeStart` 0 and `timeSpan` 0.855 s (415 samples at 500 Hz plus channel 1's 0.025 offset), driving the pointer event at the device x that maps to 368.0, so `t = 368 * 0.855 / 600 = 0.5244` s, and asserting the readout text against the hand-computed value at that x | A readout that reports the raw 1000, one that floors and reports sample 249's -1.5, one that ignores the offset and reads index 262, one that reports the pointer's continuous value like cornerstone, one checked against `readWaveformPoint` itself instead of the hand-computed value, or a second value source beside the draw's vector | Integrated browser |
| AC20 | While `vp.signalDisplayed` is true, no image control acts on the samples. Window level, presets, invert, rotate, flip, one to one, cine, measure, region window, marks and annotations each refuse with their named sentence, the corners, scale, edges, ref lines and ink are not written, and showing an image in the cell restores every painter | Browser case toggling each control over a drawn ECG and then over an image, reading computed visibility | A window applied to samples, a painter writing image labels over the traces, or a field that never clears | Integrated browser |
| AC21 | The lifecycle holds. A source switch during a pending load discards the reply, a local refusal shows the named fault and a remote refusal keeps the last remote frame, release then reopen draws again, a duplicate release changes nothing, and a retry after refusal with a valid instance works | Browser case on both routes with the load held past the switch, reading the fault element and the remote status line | A late trace published after the switch, a stale label or readout, or a duplicated surface | Integrated browser |
| AC22 | The remote ECG route works after F-202 lands. `stage_body` runs `read_waveform` once at stage time and keeps the record, the stage kind routes the display to `waveform_staged`, the record buffer is bounded against `MAX_BULK_BYTES`, the staged body and boundary are released once the record is built and the body is freed (S5, `F-202-design.md` 1094 to 1096 and 1140 as this branch modifies it), `alloc` returns 0 while the record is kept and `release_body` returns 1 the first call and 0 the second, the staged body is posted once, the record is transferred once, and `parseCount` reads 1 with any re-parse incrementing it, the re-parse case it exists for (D6) | Browser case over the real workers with the message spies of F-202's AC12 pattern, a Rust record test, a Rust duplicate-stage refusal test asserting no body is staged after the refusal, a Rust test asserting the staged body and boundary are released once the record is built, a Rust test asserting `alloc` returns 0 while a waveform record is kept, a Rust test asserting `release_body` returns 1 the first call and 0 the second, a Rust test asserting that after `release_body` returns 1, `alloc` returns a nonzero address and `waveform_staged` refuses with nothing staged, a Rust test asserting a reader-refusing stage releases the body, keeps nothing and leaves the next `alloc` nonzero, and a Rust retention test over the kept stage state asserting it is exactly the record bytes, the UID triple and the kind and nothing else | Keeping the `ParsedDicom` in the stage state, which the retention test fails because the kept state would name more than the three fields, holding the staged body after the record is built, which the release test fails, a `release_body` that reports 1 but keeps the record, which the post-release alloc test fails, a re-parsing `waveform_staged`, an unbounded record allocation, the page choosing the route, or samples posted to the page | Implementation, then integrated browser, after F-202 |
| AC23 | The remote ECG path holds the boundary. The page's `message` listener walk finds no ArrayBuffer from worker to page during an ECG display, the render worker's counted adapter wrapper reads zero `requestAdapter` calls during the ECG display, `ecg-view` batches arrive one per animation frame, the page's outbound transfer set is exactly F-202 AC12's set (`F-202-design.md` line 1751), and the page's inbound ECG messages carry no transfer either (N7): the `ecg-view` batch carries the readout request and the reply as plain object fields with no transfer list (S4) | The F-202 AC12 and AC14 observation patterns applied to the ECG route | A pixel style export of samples, a per event readout message, a transferred readout buffer in either direction that would grow F-202 AC12's set, or a signal path that resolves a tier or requests an adapter | Integrated browser, after F-202 |
| AC24 | Every resolved tier draws. The local route is the native server and the remote route is the worker's 2D canvas, so the CI browser job, `viewer-browser` at `.github/workflows/ci.yml:409` on `ubuntu-latest`, which provisions no GPU, draws the same traces as an equipped host, and the forced no GPU case is that CI run itself | The `viewer-browser` suite as registered in `bin/ocelli.sh`, which that CI job runs | An ECG that reports unavailable because imaging GPU support is absent, or a signal path that silently needs an adapter | Integrated browser |
| AC25 | The standing suites pass unchanged. `bin/ocelli.sh gate test`, `gate clippy`, `gate viewer-browser`, `gate prose`, `gate wasm`, `gate docs`, `gate deviations`, `gate pins` and the decode size record all hold, with the decode budget re-baselined once through the accept path, and no render budget movement, because there is no render build change (D1, S6, Compatibility) | The gates, exit codes read from the commands | A changed local expectation, a widened tolerance, or a silent budget edit | Build and integration |
| AC26 | The More row and the documents state the truth. `more.html`'s F-265 row moves to the delivered state and names the supported set, the refusals, the caliper and the measured cornerstone comparison, including that cornerstone draws the first group raw with a fixed 0.001 calibration module and truncates silently. The row names what is at the floor and what is still below it, the fake volume `getImageData`. It states, under Open question 2 (b), that no waveform timing is published (N4). It names that both skews absent is zero skew (S2) and that `WAVEFORM_MAX_SAMPLES` refuses a 12-channel 200 Hz recording longer than 1747.625 s (349,525 samples per channel) (S9) | The More snapshot check and a read of the three documents | A claim of all waveform formats, of multiple groups, of calibration parity with the reference, a sweepSpeed behaviour claim, a waveform timing claim, or an unlisted below-floor item | Integration and docs |
| AC27 | The canvas handback is clean through F-202's own commit path, with no new export (D1). Image A settled, then an ECG drawn, then image A again in the same viewport: the worker clears the suppress flag, the selection's commit runs (`commit_current_frame` at `session.rs:328` or `show_resident` at `:512`), `adopt_cpu_source` calls `note_new_source` (`cpu.rs:266` to `:271`) setting `needs_draw` and clearing `settled`, and the next publish blits A's pixels with `blit_retained` (`canvas.rs:1090` to `:1103`), so the canvas shows A's pixels and no trace pixel | Browser case over the real workers after F-202, reading the canvas through a scratch copy after each transition and asserting A's pixels return and no lane row keeps trace pixels | A worker that republishes without a commit, so the settled uninvalidated raster reports wrote=false and `publish_after` returns without blitting (`canvas.rs:901` to `:907`, `cpu.rs:555` to `:557`), leaving traces on screen | Integrated browser, after F-202 |
| AC28 | A resize while an ECG shows redraws the signal. `resizeCpuCanvas` clears the bitmap on an extent change (`canvas.rs` 858 to 861) and the worker redraws the ECG from its held record in the same frame, so the canvas never keeps a cleared or half-drawn signal | Browser case over the real workers after F-202, resizing the viewport during an ECG display and asserting trace pixels return on the new extent | A resize that blanks the signal until the next interaction, or one that redraws on an unchanged extent where nothing was cleared | Integrated browser, after F-202 |
| AC29 | The group paper grid lands on hand-computed device positions, on the 8 device pixel floor of round 1's D5, with the group's union range of round 4's DF1 and SM1. A voltage group whose union range is 1000 uV, `laneHeightPx` 150, fits `pxPerUnit = 150 / (1000 * 1.25) = 0.12` px per uV for every lane in the group, so 100 uV minors draw every 12 px and 500 uV majors every 60 px, and a narrower uV lane in the same group draws the same 12 and 60 px spacings, its relative amplitude kept. The mixed-unit fixture: a uV lane spanning [-500, 500] uV, an mV lane spanning [-0.1, 0.3] mV, one mm[Hg] lane of range 200 at the same 150 px, and a fourth channel coded uV whose status carries UNCALIBRATED, carried raw per AC13 with raw samples spanning [-3000, 3000], the uV lane first in channel order. The voltage group's union is [-500, 500] uV, range 1000 uV, so both voltage lanes share 0.12 px per uV, the mV lane's values converted by 1 mV = 1000 uV and its 0.1 mV minor drawing the same 12 px, and the mm[Hg] lane's own pressure group fits `150 / (200 * 1.25) = 0.6` px per mm[Hg], adaptive rule 100 units, so its minor draws every 60 px and its major every 300 px (recomputed this session). The UNCALIBRATED uV-coded lane is in the one uncalibrated group in raw sample units, never in the voltage union, in either channel order: the voltage group's union and spacings are unchanged by it, still [-500, 500] uV and 12 and 60 px, and the lane draws the adaptive rule in raw units, `150 / (6000 * 1.25) = 0.02` px per raw unit, so 400 raw minors draw every 8 px and 2000 raw majors every 40 px (recomputed this session). An mV-first variant of the same shape, the mV lane [-0.1, 0.3] mV first in channel order and the uV lane spanning [-300, 300] uV, gives the voltage group the union [-300, 300] uV, 0.6 mV, still normalised in uV: `150 / (600 * 1.25) = 0.2` px per uV, so the 0.1 mV minor draws every 20 px and the 0.5 mV major every 100 px (recomputed this session), the floor applied in the fixed uV unit and never in the first lane's mV. The view's `amplitudeScale` 2 on the mixed fixture's 1000 uV union gives an effective 0.24 px per uV, `{24, 120}` (recomputed this session, D3). A voltage union of 2000 uV fits 0.06 px per uV, the 6 px minors are below the floor and are skipped, majors draw every 30 px. A voltage union of 8000 uV fits 0.015 px per uV, 500 uV is 7.5 px, below the floor, and the lane draws no horizontal grid. The time grid at 600 px over 10 s draws 0.2 s majors every 12 px and skips the 2.4 px 0.04 s minors, and after a zoom to 5 s it draws majors every 24 px (D3) | Unit tests over `paperGridPx` asserting `{minorPx: 12, majorPx: 60}` for the 1000 uV union, `{minorPx: 60, majorPx: 300}` for the mm[Hg] lane, `{minorPx: 8, majorPx: 40}` for the UNCALIBRATED lane's raw group, `{minorPx: 20, majorPx: 100}` for the mV-first variant's voltage group, `{minorPx: 24, majorPx: 120}` at the view's amplitudeScale 2, `{minorPx: null, majorPx: 30}` and `{minorPx: null, majorPx: null}`, a unit test over `timeGridPx` asserting `{minorPx: null, majorPx: 12}` and the zoomed `{minorPx: null, majorPx: 24}`, and a browser case reading the drawn line positions, including the mV lane in the shared voltage group and the mm[Hg] lane in its own, the UNCALIBRATED uV-coded lane on its adaptive rule with the voltage lanes' spacings unchanged, and the mV-first variant drawn identically in uV | Cornerstone's 100-unit adaptive rule applied to calibrated values, which draws a doubling ladder instead of paper lines (ECGUtilities.js 141 to 144), one global scale over every unit, which draws the mm[Hg] lane's 100 unit minor at the voltage group's 12 px, uV and mV scaled separately, which fits the mV lane to its own 400 uV range and draws its 0.1 mV minor at 30 px, a per-lane fit that gives a narrower same-unit lane its own scale and destroys the shared relative amplitudes, the round 3 D2 defect, a 1000x mV/uV error, the floor applied in the first lane's mV, which clamps the 0.6 mV union to 1000 uV and draws a 12 px minor, grouping by code alone, which puts the raw UNCALIBRATED uV lane into the voltage union, growing it to [-3000, 3000] uV and drawing the calibrated voltage lanes' 100 uV minors at 2 px, skipped, and their 500 uV majors at 10 px (recomputed this session), or a grid left at the unzoomed spacing | Implementation, then integrated browser |

Rows AC2 to AC14, AC18 and AC29 name their fixtures as written first.
The expected values are derived from C.10.9.1.7, C.10.9.1.4.2, C.10.9.1.6
and PS3.5 6.2 by hand and shown working in comments before the code
exists, per HLD 27.2 R2 and the implement feature order. One constant in
the reader is mutated after green, the fixture re-run, the red confirmed,
then reverted. The AC29 grid spacings derive from the device floor rule
of item 8 and the round 3 D2 and D3 recomputations, not from
C.10.9.1.8, which fixes no device mapping (N5).

## Approach

The smallest implementation in the transcribed source, in build order.

1. **The reader and its fixtures.** Write the fixtures for AC2, AC3, AC4
   and AC5 with their expected vectors derived from the quoted sentences,
   watch them fail, then write `crates/ocelli-dicom/src/waveform.rs` over
   `ParsedDicom`'s object the way `frame_open.rs` reads per-frame
   attributes. Mutate one constant, confirm red, revert. `check` and
   `test` on the crate. Then the refusal fixtures of AC6 to AC10, AC12,
   AC13 and AC14, and the S1 measurement at the limit.
2. **The shared module.** `packages/core/src/waveform.ts` with the record
   parser, the draw, the readout, the caliper, the decimation,
   `paperGridPx` and `timeGridPx` (N6), exported
   from `index.ts`. Its unit tests drive `parseWaveformRecord`'s refusals
   including the unaligned header case, the view mapping round trip,
   `columnExtremes`, `paperGridPx` and `timeGridPx`.
3. **The local route and the page.** `examples/folder-viewer/src/waveform.rs`
   and the `serve.rs` route, then the page pieces of Scope item 5,
   fixtures first for the thumbnail and the painter gate. The synthetic
   ECG files for the browser cases are built in the suite the way
   `colour.mjs` builds instances with `longEl` and `shortEl` from
   `tools/bench/src/viewer_work.mjs` (lines 198 and 185, read this
   session), never from `corpus/data`.
4. **The remote route, after F-202 lands.** The `stage_body` branch, the
   decode exports, the worker handlers, the page's remote ECG entries and
   the decode budget re-baseline, raw and gzip, once.
5. **Docs and gates.** `more.html`, `use.html`, `README.md`, the LLD
   files, and the full gate set of AC25.

Rejected alternatives, recorded so they stay rejected. Rendering to a
raster in Rust needs a text rasterizer or a second overlay producer, and
re-requests per pan step a signal transform does not need. Handing the
page raw samples puts the calibration arithmetic in a second language.
Drawing with the wgpu pipeline ties a signal to the GPU tiers for no
benefit and contradicts AC24. A separate ECG panel page is the second
showcase the operator's one viewer instruction refuses.

## Dependencies, write ownership and resources

Declared dependencies. F-245 is integrated, F-202 approved and not
built, F-017 done. The story starts only when F-202 is done, because
`/start-feature` requires every dependency in the story's row to be done
(`.claude/commands/start-feature.md` line 16), and F-262 cannot close
while this workflow is missing.

The exact write set (D7). New files: `crates/ocelli-dicom/src/waveform.rs`,
`crates/ocelli-dicom/tests/waveform.rs`,
`crates/ocelli-wasm/src/remote_waveform.rs`,
`packages/core/src/waveform.ts`, `packages/core/src/waveform.test.ts`,
`examples/folder-viewer/src/waveform.rs`,
`examples/folder-viewer/tests/browser/waveform.mjs`. Modified:
`crates/ocelli-dicom/src/lib.rs` one module line,
`crates/ocelli-wasm/src/lib.rs` one `mod` line under the decode-worker
feature, the exports living in `remote_waveform.rs` (N6),
`crates/ocelli-wasm/src/remote.rs` the stage body branch,
`packages/core/src/index.ts` one export line,
`examples/folder-viewer/src/serve.rs` the route and the library list,
`examples/folder-viewer/src/preview.rs` the `inspect_json` waveform field,
`examples/folder-viewer/src/lib.rs` one `mod waveform` line,
`examples/folder-viewer/src/page.html` the Scope item 5 pieces,
`examples/folder-viewer/src/render-worker.js` and
`examples/folder-viewer/src/decode-worker.js` the ECG handlers, flag and
redraw, both F-202 files,
`bin/ocelli.sh` the `viewer-browser` suite list at line 70 and its
runner registration in the gate case at line 236,
`ci/wasm-decode-size.json` re-baselined once, `README.md`,
`examples/folder-viewer/src/use.html`,
`examples/folder-viewer/src/more.html` and the LLD files below.
`tools/bench/subjects.json` and its runner
`tools/bench/src/runners/viewer_ecg_first_draw.mjs` join only if Open
question 2 is answered
(a). `Cargo.lock` changes only if cargo moves it, no new package.
`F-273-design.md` is never opened by this story and is excluded from
every grep this plan and its implementer run.

What waits on F-202's landing: `remote_waveform.rs` and the two decode
exports, the `stage_body` waveform branch, the render worker's ECG
handlers and the page's remote ECG entries, and the decode budget
re-baseline after F-202's own. What does not wait: the reader, its
fixtures, `packages/core/src/waveform.ts`, the local route, the local
page path and the documents. The worker flag and the resize redraw live
in F-202's `render-worker.js` and wait. If F-202 lands with different
export names, this plan's citations of its surface are re-read before
item 4 and the contradiction is reported.

Source level dependencies. The reader needs no new crate dependency. The
decode build's allowlist is F-202's recorded trio and gains nothing,
because `ocelli-dicom` is already on it. The page and the render worker
both import the new leaf, so `LIBRARY_FILES` and
`packages/core/src/index.ts` change in the same commit.

Files that cannot have concurrent writers, with the S48 stories that
name each (D7). `page.html` is F-202's first, then this story's, its page
edits integrated after the stories that land before them with their line
citations re-read. `serve.rs` is F-202's first, also named by F-248,
F-250, F-263, F-275, F-277 and F-279. `preview.rs` is named by F-202,
F-250, F-274 and F-277. `lib.rs` by F-202, F-248, F-250 and F-263.
`bin/ocelli.sh` by F-202, F-248, F-250, F-263, F-274, F-275, F-277 and
F-279. `more.html`, `use.html` and `README.md` by about ten S48 stories
including F-277 and F-279.
`crates/ocelli-wasm/src/remote.rs` is F-202's,
then this story's. `ci/wasm-decode-size.json` is re-baselined by F-202 and
then once more by this story, in that order. `packages/core/src/index.ts`
gains one export line. No S48 story writes
`crates/ocelli-wasm/src/canvas.rs` or `crates/ocelli-wasm/src/session.rs`
in this story's write set, which D1 removed: F-202's plan cites lines
inside them and names no edit to either file, and F-279's plan cites
`session.rs` as a cache reader.

Exclusive resources. The `viewer-browser` suite's viewer process and
browser are its own for its run. The ECG route requests no adapter, which
is what AC23 observes. No GPU gate input changes.

## Verification and evidence reuse

Focused checks while iterating: `bin/ocelli.sh check ocelli-dicom`,
`bin/ocelli.sh test ocelli-dicom`, `bin/ocelli.sh clippy
ocelli-dicom`, then `npm run test`, `npm run lint` and `npm run
typecheck` for the shared module and the page, and `bin/ocelli.sh gate
viewer-browser` for the page cases, exit codes read from the commands.

Final required profile: the feature profile over the final staged tree,
with `gate test`, `gate clippy`, `gate viewer-browser`, `gate wasm`,
`gate prose`, `gate docs`, `gate deviations`, `gate pins` and the decode
size record. The decode budget is re-baselined once through the
`--accept-decode-size` path F-202 adds, with the recorded cause, never
`--accept-size`. There is no render budget change to confirm (D1, S6).

The S1 measurement. The implementer measures the reader's parse and a
full zoom-out draw at `WAVEFORM_MAX_SAMPLES` and records both numbers in
`.claude/scratch/F-265-progress.md` with the machine class. The
measurement validates the limit, is not a benchmark claim, and no
tolerance depends on it. If it shows the limit is wrong for the machine
class, that is a design-plan change with the recorded numbers, not a
quiet constant edit.

Evidence identities. The fixtures' synthetic instances are built in the
test files, their bytes derived from the quoted sentences, their
identities recorded in the test names. The browser cases run against the
real server and workers on `0f6e4558` plus the story's tree. The
cornerstone observations are source reads on the pinned 5.8.2 tree, named
by file and line, not measurements, and the More row says so. Any change
to `crates/ocelli-dicom/src/waveform.rs`, the record layout, or the
shared module invalidates the fixtures and the browser cases. A rebase
over F-202's landing invalidates the remote rows and they are re-run,
and F-202's landing moves `page.html`'s lines, so the page citations are
re-read at implementation. No waveform timing is published, a missing
observation does not become a passed row, and no row depends on an
unrun measurement.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only. The two decode exports live in
  `crates/ocelli-wasm/src/remote_waveform.rs` under the decode-worker
  feature, one `mod` line in `lib.rs` (N6), following the
  `#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]` pattern of
  `ocelli_version` (`crates/ocelli-wasm/src/lib.rs:70` to `:72`).
- Pixels across the boundary: no. The record is not pixels. On the
  remote route it crosses decode to render once as a transferred
  `ArrayBuffer`, the shape section 24 gives a frame. On the local route
  the calibrated vectors are the display data the native server hands the
  page, where the local route already puts display bytes, and the page
  applies only the view transform.
- Render-loop allocation: none. The reader pre-sizes from checked
  counts before any allocation. The draw iterates the held
  `Float32Array`, tracks each column's extremes in two locals, and
  strokes native paths, allocating nothing per frame. The remote
  `ecg-view` batch is one message per animation frame.
- unsafe: none.
- Tier A (WebGPU): full. The signal path uses no GPU device, no adapter
  and no compute, identical where tier A resolves.
- Tier B (WebGL2): full. Same path, same reason.
- Tier C (CPU): full. The local route is the native server's CPU code
  and the remote route is a Canvas2D draw needing no adapter. The forced
  no GPU case is the `viewer-browser` CI job at
  `.github/workflows/ci.yml:409` on `ubuntu-latest`, and it draws the
  traces.

All three rows are the same answer because the feature declares no GPU
dependency at all. That is the AC23 and AC24 observation, not an omission.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | Deinterleave, byte order, sign extension and its refusal, calibration and its refusal, skews and the zero-skew case, padding NaN with an unextended padding word, channel status and the class admission, hand-computed against C.10.9.1.7, C.10.9.1.4.2, C.10.9.1.6, the C.10.9 table and PS3.5 6.2 | `crates/ocelli-dicom/tests/waveform.rs` |
| unit | The refusal code strings are exactly the documented `waveform-*` names, asserted per `WaveformError` variant, so a typo or a rename of one code fails a test | `crates/ocelli-dicom/src/waveform.rs` under `#[cfg(test)]` |
| unit | The kept stage state holds exactly the record bytes, the UID triple and the kind, the D6 retention proof, the staged body released once the record is built, `alloc` returning 0 while the record is kept, `release_body` returning 1 then 0, a duplicate stage leaving no body, the S3 post-release `alloc` nonzero with `waveform_staged` refusing, and a reader-refusing stage releasing the body, keeping nothing and leaving the next alloc nonzero | `crates/ocelli-wasm/src/remote_waveform.rs` under `#[cfg(test)]` |
| unit | The record parser's bounds, the 4-byte alignment refusal with a header whose unpadded length is 1 mod 4, and the optional `parseCount` handling | `packages/core/src/waveform.test.ts` |
| property | The view mapping round trip, device point to sample time and value and back, within epsilon | `packages/core/src/waveform.test.ts` |
| unit | `columnExtremes` returns each column's minimum and maximum indexes, including the spike column, and `paperGridPx` and `timeGridPx` return the AC29 spacings for the voltage group's uV call, the mm[Hg] group, the uncalibrated group's raw call and the time axis, with grouping, conversion and lane order covered by the browser case (AC29) | `packages/core/src/waveform.test.ts` |
| unit | The local route's serialization and refusal codes | `examples/folder-viewer/src/waveform.rs` under `#[cfg(test)]` |
| browser | The local draw, controls, caliper, readout, painter gate, lifecycle and refusal cases over the real page and server | `examples/folder-viewer/tests/browser/waveform.mjs` |
| browser | The remote ECG route over the real workers, after F-202 | The same suite, gated on F-202's landing |

There is no `golden` row, the oracle's reference half has no ECG
comparator, so the arithmetic evidence is the fixtures and the pinned
cornerstone source comparison. `fixture` is mandatory and present for
every piece of the calibration and decode arithmetic, per HLD 27.2 R3.

## Parity surface covered

`docs/hld/B-parity-surface.md` line 24, the Viewport types row. This
story establishes the ECG entry of that row in the one viewer, against
cornerstone 5.8.2's `ecg` and `ecgNext` pair, with the departures named in
AC26. The row does not close, it counts twelve viewport types and one
story delivers one. The other types, the tool classes, the blend modes
and the adapters are untouched.

## Deviations

None. The ECG path adds no new dependency graph edge, no second
arithmetic copy, no tier divergence and no boundary exception. The record
crosses worker to worker as frames do, which section 24 already
specifies.

## LLD impact

`docs/lld/dicom-ingest.md` gains the waveform reader, its limits, its
five-class admission and its refusal codes. `docs/lld/public-api.md` gains the
`waveform.ts` export and its functions. `docs/lld/build-targets.md`
gains the `/waveform` route, the `LIBRARY_FILES` entry, the two decode
exports and the decode budget re-baseline. `docs/lld/feature-availability.md`
gains the ECG status line and what waits on F-202. `docs/lld/README.md`
gains the index entries. `/complete-feature` step 9 writes each.

## User-facing documentation impact

`README.md`'s viewer feature list gains one sentence on opening an ECG
locally and remotely. `examples/folder-viewer/src/use.html` gains the ECG
section: the supported SOP classes, the single group rule, the controls
including the caliper, the readout, every refusal sentence with its
meaning, and the named limit that `WAVEFORM_MAX_SAMPLES` refuses a
12-channel 200 Hz recording longer than 1747.625 s (349,525 samples per channel) (S9).
The existing `use.html` line 974 sentence about `WAVEFORM` items in
`writeKeyObjects` stays true and unchanged, the KOS writer is untouched,
and the new ECG section is written so it does not contradict it.
`examples/folder-viewer/src/more.html`'s F-265 row at line 162 moves from
"Not yet" to the delivered state with the supported set, the refusals,
the floor list, the zero-skew ruling (S2) and the measured cornerstone
comparison. No story ID appears in product copy, the row text names the
capability and the delivery cell keeps `S48: F-265`.

## Original consolidated questions, now answered

Open question 1 (non-ECG classes) was closed by round 2's D1 and open
question 3 (Ambulatory `SB`) by round 2's S6, recorded in the round 2
amendment. Open question 4 (the thumbnail) was closed by round 3's D5:
modality text only, from the inspect `modality` field
(`preview.rs:3511`), matching cornerstone's no-ECG-thumbnail behaviour
(`loadImageToCanvas.js:8` to `:60`). The numbering keeps the round 2
numbers.

2. **A waveform bench subject.** Options. (a) Register a
   `viewer.ecg_first_draw` row in `tools/bench/subjects.json` and land
   its runner `tools/bench/src/runners/viewer_ecg_first_draw.mjs` in the
   same story, which joins the write set and gains an AC, because
   `scripts/bench_check.py:245` to `:249` refuses a done story whose
   subject has no runner, so a definition-only row turns `gate bench`
   red at completion (D4). (b) Publish no waveform timing and register
   nothing, naming the absence in the More row, and propose a follow-up
   row for the coordinator that lands the subject with its runner.
   Recommendation. (b), because the runner is a real instrument on the
   worker path that exists only after F-202, a timing claim is not this
   story's deliverable, and the registry's rule is that a done subject
   has a runner. Under (b) AC26 names the bench absence in the More row,
   the honesty sentence beside the standing gates. Deferral under (b) leaves the registry blind to a subject the
   project will eventually measure, and under (a) it adds a browser
   runner to this story's critical path. Decision owner. The operator,
   because the registry is a standing commitment about what this project
   will measure.

## Open questions

None. The2026-11-14 Operator decision section records the selected option.
Historical alternatives above remain for rationale. Conditional proofs and
implementation observations retain their stated acceptance owners and are
not passed by the operator answer.


## Coordinator readout interface clarification

The independent preflight in
`.claude/reviews/F-265-readout-interface-codex-pass-1.md` confirms these
narrow clarifications of the lead unit rule and the existing consumer map.
They add no acceptance threshold or operator decision.

`readWaveformPoint` returns `unit: string` beside `channel`, `timeSeconds`
and `value`. The unit is the channel's own supplied calibrated unit. An empty
unit or a status containing UNCALIBRATED yields the empty string and a raw
sample value. Neither readout converts to a drawing group's unit or applies
calibration again. The returned channel is the original header index.

Caliper points are readonly `{ x: number, y: number }` values in raw device
pixels. Visible channels compact in header order into equal-height lanes.
Lane intervals are half-open, an exact internal boundary selecting the next
visible lane. A readout or caliper start outside `[0, deviceHeight)` selects
no lane. No visible lane, invalid dimensions, a nonfinite coordinate or an
unusable view returns null. Finite x outside the canvas still uses the
approved rounded sample-index clamp. A selected padding NaN returns null.

The caliper selects its owning channel once from p0. Both endpoints use that
channel's samples and unit even if p1.y crosses another lane or the canvas
boundary. No values from different channels are subtracted. Both endpoints
must have finite coordinates, but p1.y never changes the owning lane.

Compute the sample index from the relative expression
`round(((timeStart - channelOffset) + (x / deviceWidth) * timeSpan) * fs)`,
then clamp to the channel's sample range. This is the approved equation
rearranged to preserve sample selection when a large common offset would
cancel a small time increment. An unusable numerical mapping returns null.
The reported absolute sample time remains `channelOffset + index / fs` in
representable seconds. Caliper elapsed time uses `abs(index1 - index0) / fs`
to preserve the delta independently of absolute timestamp rounding. Its
value delta remains the absolute difference of the same-channel samples.

These are shared-module interface choices. Draw, producer, viewer and remote
integration still require their own implementation and evidence. Public
entrypoint export still waits for the library serving closure.

## Coordinator draw preparation and placement clarification

This clarifies Scope 3, S8 and AC15, AC18 and AC29 before draw authoring.
It changes no tolerance, benchmark requirement or operator decision.

`WaveformView` adds optional `showGrid` and `lineWidth`. Absent values mean
true and 1. `defaultWaveformView` returns both explicitly so Reset restores
them. Line width is positive finite device pixels and affects traces only.
Baseline width remains 2 and grid width 1. Draw applies no DPR multiplier.
An invalid view, dimensions or supplied style returns without touching the
canvas, matching the existing unusable-view disposition.

`prepareWaveform(ctx, samples, header)` runs outside animation-frame drawing
when either planned consumer installs a record. It scans finite samples,
prepares unit groups, extrema, label strings and measured text widths, and
allocates reusable draw scratch. Samples and header remain immutable while
installed. A changed record, context or font environment requires preparation
again. Preparation is weakly owned by the original header, with weak context
keys if context-specific entries are needed. No global last-record reference
or context-only strong map may retain a replaced record's sample buffer.
No full sample copy is introduced.

`drawWaveform(ctx, samples, header, view, width, height)` keeps its approved
signature. A missing preparation or mismatched samples or header throws the
existing `waveform-record` structural error before touching the canvas.
Preparation measures labels using explicit 14px monospace under saved and
restored canvas state. Draw sets that same font under save and restore.
Ambient caller font is not an identity guard. An underlying font-environment
change requires owner-triggered reprepare and is not automatically detected.
Draw never prepares lazily. The three existing helpers
`columnExtremes`, `paperGridPx` and `timeGridPx` accept optional caller-owned
output storage. With storage they reset and write it and return that same
object or tuple. Without storage they preserve the existing fresh-result API
and arithmetic. Draw uses prepared storage and scalar loops, without array
or object construction, closures, string assembly or `measureText` calls.
This rule applies to successfully prepared draws. Structural refusal may
allocate an error. It is a source-level application allocation rule, not a
measured heap claim about canvas internals.

All channels participate in group fitting, including hidden channels. The
closed voltage conversion is uV, mV and V to uV by factors 1, 1000 and 1000000.
Other calibrated unit codes form exact-code groups. Empty units and status
containing UNCALIBRATED share one raw group. Each lane's finite extrema
include zero. An all-padding lane contributes [0, 0] to the group union,
as does a finite flat-zero lane. Union these unexpanded lane extrema first.
Only a flat group result uses [-1, 1] in its fixed group unit. Then apply
`max(1, groupMax-groupMin)`. For its own baseline placement a flat-zero or
all-padding lane uses own minimum -1 separately, without expanding the group
union. Readout and caliper values keep their own channel units unchanged.

Zero visible lanes is a valid clearing draw. Paint the black background and,
when enabled, the viewport time grid. Draw no lane traces, baselines, labels
or amplitude grid, and do not divide by the visible count in that case.
Visible lanes otherwise compact in header order. Let `laneH=height/visibleCount`,
`laneBottom=(ordinal+1)*laneH`, and
`basePxPerUnit=laneH/(groupRange*1.25)`. The zero baseline is
`laneBottom+ownFixedUnitMin*basePxPerUnit-amplitudeOffset`. Sample y subtracts
`valueInFixedUnits*basePxPerUnit*amplitudeScale` from that baseline. Amplitude
zoom therefore does not relocate the zero line. There is no extra lane gap.
Labels stay at lane top. Use the canvas bounds for clipping, without adding
per-lane clipping that would change gain behavior.

For height 150 and group range 1000 uV, scale is 0.12. A lane spanning
[-500, 500] has baseline 90 and those endpoints at 150 and 30. A lane spanning
[-100, 300] in the same group has baseline 138 and endpoints 150 and 102.
At amplitude scale 2, the first baseline stays 90 and value 500 maps to -30.
Amplitude offset 10 moves that baseline to 80. These are placement golds,
not screenshot tolerances.

Trace x computes `(channelOffset-timeStart)+index/fs` before mapping by
width/timeSpan. Time grids use absolute record-origin multiples of 0.04 and
0.2 seconds with bounded finite index arithmetic, avoiding repeated addition
that can stop advancing at a large timestamp. Grid visibility affects both
grid colours, not baseline, traces or labels. Every draw establishes identity
transform and explicit drawing state, preserving the caller's state on exit.

Author and review two bounded components. First implement preparation and the
full-resolution renderer with recording-context controls. Then add AC18
column decimation above 2*width samples. Columns are half-open. Selected min
and max vertices appear in increasing sample-index order, with a singleton
once and at most two selected vertices per column. Scan intervening original
indices to break paths across NaN without adding extra vertices per run.
Keep full-resolution behavior at and below the threshold.

Neither component exports the public entrypoint or implements producer,
serving, page or worker routing. Recording-context checks establish commands
and coordinates, not actual canvas pixels, browser DPR or allocation metrics.


## Coordinator decimation boundary clarification

This refines AC18's half-open columns before component B. Count sample
centres in the visible interval `[0, width)` to choose the decimation path,
using full resolution when that count is at most `2*width`. Device columns
are `[c, min(c+1, width))` for integer c from zero to `ceil(width)-1`. A
fractional final column is included. Each selects at most two extrema in
ascending original index order. Equal extrema select one vertex.

Preserve at most one crossing neighbour before and after the visible
interval, as the full-resolution path does. These outside vertices are not
members of a device column. The panned trace therefore has at most
`2*ceil(width)+2` selected vertices, with the two additional vertices only
when crossing neighbours exist. The unpanned AC18 fixture remains bounded
by two vertices per column. Scan original samples between selected vertices
for NaN and begin a new subpath after any gap. This adds no selected vertex
for a finite run and does not join across padding.

Independent review is required before implementing this clarification.


## Coordinator shared draw result and local first-commit clarification

Approved bounded design clarification after independent pass1,0D0S0N. Implementation and actual browser acceptance remain open.

The actual shared drawWaveform provider currently returns void for both a
completed draw and a no-touch preflight refusal. A valid parsed/prepared
record can have fs1e308 and three samples: duration3e-308 is finite positive,
but a device width800 divided by it is infinite. The shared draw correctly
returns before touching the canvas. The new page nevertheless marks that
record displayed after its resized backing was cleared. This is a consumer
commit defect, not a reason to clamp frequency, duplicate draw geometry in
the shell or change a numeric threshold.

Change the existing shared drawWaveform return type from void to boolean.
Every existing no-touch early return yields false. A completed draw yields
true only after normal drawing and context restoration. Existing thrown
provider/context failures still throw. Preserve every numeric branch, sample,
point, colour, clipping, grid, label and decimation rule. Existing callers
that ignore the result remain compatible. This introduces no new function,
wrapper, public index export or duplicated arithmetic.

The local page commits signalDisplayed and resolves first readiness true
only for a true result from that actual shared provider. A false result or
thrown first draw reports waveform-record, resolves readiness false, retires
its record/request/context ownership and leaves signalDisplayed false. Do
not keep a refused first record eligible for later resize or control RAF.
A failure while redrawing an already committed record reports the same named
fault and retires its ownership, without claiming a successful redraw or
retaining false displayed authority. Do not alter a published remote canvas
or borrow a hidden local image's painters during this cleanup.

Shared API documentation and the existing canonical F265 plan's signature
must say boolean, with clear no-touch false and completed true semantics.
The remote ECG consumer, still unimplemented, has the same commit obligation.
Default view/preparation providers remain unchanged. No tolerance, clamp,
manifest, budget, source interpretation or source ceiling changes.

Controls must retain prior actual draw golds, add true on an ordinary draw,
false with zero canvas writes for the representable-input/nonrepresentable
mapping case, and false for the existing invalid-view no-touch cases. The
page composition must use the real shared parser, preparation and draw for
fs1e308, observe false readiness, no displayed flag, a named fault and retired
record. A normal draw must still commit true. Old page semantics already
fail this exact control, distinct from compiler failure or a mocked false.

Separately, entering local waveform ownership retires this cell's previously
queued image-wheel RAF and pending delta before fetching or drawing. Another
cell's queued wheel work remains intact. This is the existing lifecycle
requirement, not a new interaction policy. Test the actual queueSlice callback
under a cancelAnimationFrame model that removes cancelled callbacks, then
normal waveform first draw. Keep ECM controls/gestures/readout/calipers and
remote ECG implementation explicitly open in this first slice.


## Coordinator remote native stage kind clarification

Approved bounded clarification. Independent corrected design pass2 reports0D0S0N at SHAdb21cf434c457c7eb088c77430a7d4363d62d9228a5875b1453f2c392f1a0dfa. Runtime and whole-feature acceptance remain open.

Bounded implementation clarification for approved Scope6 and AC22. No new display arithmetic, transport channel or public core API.

The stage kind must be read from native state, because the decode worker chooses the image or waveform path from the parsed SOP class. Image stage_body continues returning its declared frame count. Successful waveform staging returns1, representing the single kept record. The76-byte image record remains unchanged. Add one private decode-build stage_kind export returning Result<u32,String>, with0 for image and1 for waveform, and staged refusal when no source is held. This scalar is read only after successful stage_body. The page neither supplies nor chooses it. Stage preset catalogue returns an empty catalogue for a waveform source.

Use one concrete native staged-source discriminant, with mutually exclusive image and waveform variants. The waveform variant retains the bounded WFM1 record and expected UID triple only. The discriminant owns the kind. Do not retain ParsedDicom, projected metadata, calibrated samples, encoded body or multipart boundary in that variant. Existing slot ticket bookkeeping can remain on the outer route. A private address or native host-test shim must not introduce another record copy or keep the source body alive.

The existing bounded parse and UID validation happen before native classification. For an accepted waveform class, call the shared read_waveform and write_waveform_record exactly once while that parsed object is available. Supply the actual counted parse value to the shared WFM1 writer. Bound the final record and capacity against MAX_STAGED_BYTES, equal to render MAX_BULK_BYTES. The existing reader sample/header bounds remain. Drop parsed object, temporary calibrated vector and body/boundary before committing the held record. No image sample preparation, frame metadata cache, codec lookup or image dimensions are required on this branch.

A reader/writer refusal after identifying a waveform releases its body slot and keeps no staged source, so the next alloc is nonzero. It returns the existing waveform-code vocabulary only, without source values. A successful waveform blocks further alloc while held. A duplicate stage preserves the held record and does not parse again, with no body slot remaining. Wrong ticket or identity never adopts a replacement. Release_body returns1 once,0 thereafter, and drops either staged variant plus any slot.

waveform_staged rechecks the retained UID triple, returns the existing byte length without reading or parsing again and refuses waveform-none for an image or empty route. Wrong expected identity returns wrong-uid, retaining the record. waveform_ptr is nonzero only for the current valid held waveform record. Image getters and76-byte facts keep their existing image-only policy. No waveform bytes go to the page, and this component does not change worker/page behavior yet.

Tests must distinguish absent image dimensions from valid waveform staging, exactly retained WFM1 bytes/UID/kind, one parse, header parseCount1, literal calibrated samples, body and boundary retirement, repeated getter without reparse, duplicate stage, alloc blocking, release1/0 and valid replacement after release. Include reader refusal followed by valid image/waveform retry, wrongUID, image-to-waveform and waveform-to-image transitions, ordinary image preset/aspect/facts controls unchanged. Native filtered controls and decode-only target checks precede actual worker acceptance. These requirements do not claim remote ECG rendering or completion.


## Coordinator remote worker protocol clarification

Approved bounded source-path protocol after independent corrected pass2,0D0S0N at SHA68548522d3cd40863a8e063b7ac281329956e67c3e2a28b760b6d99229781a8e. This settles the private message/ownership seams below. Implementation and actual remote rendering acceptance remain open. Resize stays a separate reviewed component with AC28 open.

Approved source-path clarification. No runtime result is supplied by this text. Grounded in native3da, current decode/render/page functions and shared WaveformHeader/WaveformView. This specifies one bounded source path, followed by controls/resize, with no new channel or scheduler.

## 1. Decode ownership and native stage disposition

Extend EVERY decode request to exact keys `{kind,id,generation,frame,study,series,instance}`. generation is the page's captured decode-source u32, not render generation. Require equality with the current successful stage generation before any native export, copy or transferred flag change, including image requests. Existing id remains a safe nonnegative correlation, never authorization by age. Release keeps its existing required captured generation.

A body-bearing stage also checks the source generation budget BEFORE changing the old source, catalogue, port association or native ownership and before any native release/allocation/export. At0xffffffff refuse InvalidValue with the existing static source-lifetime refusal style, preserving the old staged source and its valid captured release generation. Never wrap or reuse a generation and never acquire a native source that cannot be addressed by the required u32 protocol. Port-only bootstrap does not increment the source generation. Once exhausted, another source requires a fresh worker cohort. Tests seed the state at0xfffffffe, stage once to0xffffffff, then refuse a further body stage with old source/metadata/native calls unchanged and prove release at0xffffffff still works.

After stage_body succeeds, guarded stage_kind must return exactly0 or1. Successful staged status adds `sourceKind:0|1`, frames and presets. sourceKind is absent when staged=false. Image frames retain declared count. Waveform frames must be1 and presets empty. The page receives native disposition, never chooses or supplies a source-kind request option. Keep native stage_kind readiness/preset checks inside the existing acquired-stage cleanup transaction. Bridge failure releases an acquired source only while unpoisoned and only native release_body1 confirms retirement.

Track native acquisition separately from ready status with one scalar nativeOwned boolean: set it immediately after stage_body returns successfully, before readiness probes. A bridge refusal with release_body0 must keep nativeOwned true even if sourceKind is unknown or the waveform body ticket is already0. runRelease and legitimate replacement test nativeOwned OR outstanding ticket, only confirmed release1 or poison clears it. Otherwise a waveform bridge/refCell failure becomes an unreachable retained native record. staged continues to mean fully validated ready state, not this provisional acquisition.

On native waveform-stage refusal, clear JS staged/ticket/source metadata and nativeOwned because the native contract already dropped the body. On successful kind1, set JS ticket0 because only the record remains. Preserve existing image failed-slot ownership and borrow/refCell refusal behavior. Add exactly these known native codes to the whitelist: waveform-record, waveform-class, waveform-groups, waveform-interpretation, waveform-channels, waveform-count, waveform-too-large, waveform-truncated, waveform-extra, waveform-frequency, waveform-skew, waveform-bits-stored, waveform-sign-bits, waveform-calibration, waveform-vr, waveform-none. No arbitrary prefix match or source-value error sentence. A trap still poisons first and allows NO later export or cleanup call.

For kind1 decode require frame0, then always native waveform_staged UID requalification. Before the first transfer, read waveform_ptr, validate nonzero u32 pointer, positive bounded length and checked current-memory range, copy once with exportDecodedFrame, and send on the existing bound port:

`{kind:'waveform',id:<safe nonnegative decode correlation>,frame:0,decodeGeneration:<current decode source>,buffer:<owned ArrayBuffer>}`, transfer `[buffer]`.

No frame/facts FIFO pair, HandoffMeta, image dimensions or page buffer. Set one per-source transferred boolean only after postMessage returns. A failed call/copy/post does not consume delivery. Subsequent valid current-generation frame0 decode requests recheck native UIDs and answer ONLY plain successful status `{kind:'status',id,ok:true,staged:true,poisoned:false,generation,frames:1,presets:[],sourceKind:1}`. They do not recopy or retransmit. This status is not renderer acceptance. Clear the boolean on confirmed release, replacement or poison. One MessagePort remains bound per spawn across sources, with existing duplicate-port rules.

## 2. Source acquisition is distinct from show publication

On the render port, validate the waveform envelope's exact own keys, ArrayBuffer, bounded length, frame0 and decodeGeneration. A source-generation mismatch drops before parse and changes no current owner. For the currently owned decode generation, parse with shared parseWaveformRecord, require remote parseCount to be present positive u32, create the shared default view and prepare against the existing context. Keep one immutable source record plus mutable view for this source. No issued-id history/map, native image stack or image frame cache is needed.

A valid same-source record may arrive for an old show id and still become the source-owned retained record. It cannot publish or resurrect that show. If a CURRENT frame0 outstandingMiss exists, the retained record may answer that current renderer-issued page show/intent, even though acquisition carried a retired decode correlation id. With no current miss, retain without relay/publication, the next show uses it as a resident source. A second waveform transfer for a source already holding a record never replaces it. Once a valid record exists, ignore a later malformed duplicate and retain the valid source.

Malformed sole delivery for the currently owned decode source, before any valid record exists, is terminal for that immutable source. Send exactly plain `{kind:'source-refused',generation:<render>,decodeGeneration:<owned decode>,code:<static waveform whitelist>}`. It carries no borrowed show id or intent and no transfer. The whitelist is the waveform family listed above, with unexpected parser/preparation failures normalized to waveform-record, never raw exception text. Before any UI action the page requires the current pair/spawn, native-derived waveform source kind and BOTH captured generations to match. It then names the fault and resolves the waiting Display false, retiring all waiting shows/publication authority for that source. It must not fail another source or publish any waiting show. Recovery is explicit release/restage because successful sender transfer already consumed sole delivery. A stale-generation malformed packet is dropped before parse, not reported as the current source's failure.

The activating render stage already bumps intent before dropping the old source, bumps render generation, and binds ownedDecodeGeneration. Every show bumps that same u32 intent. Preserve these operations. Waveform first frame0 show uses the existing resident:false status and live page frame entry, retained frame0 shows produce metadata without another decode. Refuse any waveform frame other than0. No numeric id age, invented intent, second counter or separate show path.

New render-to-page plain metadata relay exact keys:

`{kind:'waveform',id:<CURRENT page show>,frame:0,generation:<render>,decodeGeneration:<owned decode>,intent,metadata,view}`.

metadata has exactly `{channels,parseCount}`. channels preserve header order, each has exactly `{label,unit,status}`, with source strings and string-or-null status, never a formatted numeric value. Bounds reuse the existing65536-byte header allowance: nonempty channel count <=65536 and aggregate UTF8 bytes of label/unit/non-null status <=65536, with no independent per-label cutoff. This is a conservative transport bound on a subset of an already validated header, not a new native source ceiling. parseCount is the actual positive u32 header field, never a default. No samples, buffers, image facts, UIDs, padding words or image dimensions reach the page.

view has exactly `{timeStart,timeSpan,amplitudeScale,amplitudeOffset,visible,showGrid,lineWidth}`. timeStart/offset finite, span/scale/width finite positive, visible boolean array exactly channels.length, showGrid boolean. Initial values come from shared defaultWaveformView, which explicitly returns style defaults, subsequent resident relays snapshot the retained current view. Do not duplicate offset/duration/group math on the page. Labels/units/status plus view are enough for UI construction, readout/caliper values stay in the render worker.

## 3. First publication and held view batches

The page consumes only the live show/frame entry matching spawn/epoch/load/source, id/frame0, both generations and actual worker intent. Native-derived sourceKind1 bypasses image Scroll, packed Fit/Window/Invert and image Settle. It does not pass through remoteFactsRelay's image validation or synthesize facts.kind2. The source-kind status is only route metadata, the record received from the paired decoder is the renderer's actual classification evidence.

Use the existing pair RAF slot and local choice fence to send one plain batch at most per RAF:

`{kind:'ecg-view',id,generation:<render>,intent,frame:0,view,readout,caliper}`.

readout is null or exact finite device `{x,y}`. caliper is null or exact `{p0:{x,y},p1:{x,y}}`. No transfer list. Null explicitly clears a prior request. page pending[id] captures its existing owner.choice, show and tuple, so a queued newer choice retires old ACK authority. No new choice counter is needed on the wire. Renderer validates the whole batch/source/current publication tuple before mutating its reusable view or calculating readouts. Copy view scalars/booleans into source-owned storage outside drawing, prepare only on record/context/font environment change, then draw once through shared drawWaveform.

Only a true draw result yields plain successful ACK:

`{kind:'ecg-view',id,ok:true,generation,intent,frame:0,drawn:true,readout:<shared result|null>,caliper:<shared result|null>}`.

Readout result exact `{channel,timeSeconds,value,unit}`, caliper exact `{channel,deltaSeconds,deltaValue,unit}`, validated against current channel count, finite values/times, nonnegative differences and string unit. Values/units come only from shared helpers. An absent request produces null. Missing/padding samples also produce null. No separate per-event reply. False or throw uses the named static waveform refusal and never an ok/drawn ACK. Retire failed draw authority per the approved shared result clarification. The page calls first showRemoteFrame only after the successful ACK still owns its live tuple/choice, then shows controls. Subsequent late ACKs cannot update readout or readiness.

Retain the actual OffscreenCanvas passed to the existing one spawn bindCpuCanvas call. Get its same2D context without rebinding. While the source is waveform, suppress every image publishCpu* arm and refuse image packed commands/Settle for it. Replacement/release/poison drops waveform record/input/publication ownership. ECG-to-image uses the existing image commit and publication path. Source data retention is not publication eligibility.

## 4. Resize reserved for a separately reviewed followup

Reserve proposed page fields `{kind:'resize',id,generation:<render>,intent,frame:0,width,height,dpr}` only. width/height are positive finite CSS dimensions and dpr positive finite, source/frame/intent ownership must precede any future native call. These are reserved design fields, not implemented or accepted by the first source-path slice. No resize ACK, resize support or AC28 acceptance is claimed here.

The followup must preflight the shared waveform drawing geometry for the future device extent BEFORE native canvas dimensions can clear the bitmap. Extract one shared preflight from drawWaveform and reuse it, preserving all existing formulas/branches rather than copying geometry into the worker. If needed, obtain the future device extent from the existing native extent provider through a private bridge. Decide exact shared preflight and native bridge API, failure handling and ordering in that separately reviewed slice. Current resizeCpuCanvas plus a later draw cannot promise rollback on false/throw and is insufficient to claim never-blanks behavior.

That slice must reuse the existing pair RAF slot for newest extent and view, qualify both with source/frame/intent, retire old-geometry readout/caliper points, and define resize/view ordering before implementation. No second scheduler or per-event channel is authorized. Existing AC28 and never-blanks requirements remain unchanged and OPEN, with no refusal exception approved.

## Review choices and actual contradictions

- Current request/reply validators admit none of these new kinds/keys, and current page always requires image Scroll/Facts/command-ACK/Settle. The described branches and uniform decode generation are explicit protocol amendments, not already supported behavior. A decode-only slice must remain unintegrated until consumers land.
- Sole malformed delivery now has the exact source-qualified terminal refusal above. Its successful wire transfer is consumed, so no retry silently retransmits. Valid retained records survive later malformed duplicates. This is source acquisition failure, separate from first/subsequent view draw failure, and never borrows show publication authority.
- Current native resize can clear the bitmap before a later shared draw refuses. No rollback or refusal exception is approved. Shared preflight/native future-extent APIs and resize ordering remain a separately reviewed followup, with AC28 OPEN. The first source-path implementation must not accept reserved resize messages or claim resize completion.
- Initial waveform metadata is intentionally available before drawtrue so the page can construct its first view, but controls/display authority stay hidden until that ACK. Do not call this relay an already displayed frame or clear old image publication solely because metadata arrived.

Acceptance controls should challenge same-UID old-generation decode, current-source old-show sole transfer reused by a newer show, duplicate decode no second transfer with native UID check, failed native stage no stale JS ticket, post throw retry, no export after poison, exact plain metadata/no page buffer, false first draw, late view/readout ACK, and source-qualified terminal malformed-delivery refusal with valid-record duplicate retention. Resize preflight/ownership controls belong to the separately reviewed followup. No actual tests or acceptance claims accompany this draft.


### Replacement cleanup compatibility ruling

The explicit release request checks nativeOwned or an outstanding ticket and requires release_body1 before claiming retirement. A legitimate new stage distinguishes the existing ownership routes. Any nativeOwned source, fully ready or provisional, requires release_body1 before replacement. When only an ordinary failed-image bulk ticket remains, preserve holdSessionBytes and its existing confirmed release_bulk retry path. A false release_bulk retains the ticket and permits no new allocation. This narrows the ambiguous replacement wording above while preserving its explicit existing-image compatibility requirement. A waveform reader refusal already retired its slot, and a provisional waveform with ticket0 remains nativeOwned until release_body confirms its drop. No existing F-202 image refusal expectation is changed by this ruling.


### Actual waveform device extent in ready metadata

Approved bounded clarification after independentpass1,0D0S0N at SHA3e5bac6bbc8754494a91d9cf7f841e14f874e18d199f31fc4d8b7ac8b64c92c4.

The approved remote source protocol uses device coordinates for ECG point and caliper requests, while the page has CSS coordinates. The renderer owns the actual bound OffscreenCanvas device extent. A placeholder HTMLCanvasElement is not reliable input before its next rendering update. Do not infer the device extent from saved CSS times DPR or from a possibly stale placeholder.

Add exactly two positive u32 scalar fields deviceWidth and deviceHeight to the strict render-to-page kind waveform ready metadata relay. They are the actual retained OffscreenCanvas.width and height used by the shared drawing and readout providers, after successful native binding. They are viewport metadata, never DICOM image dimensions or sample data. Keep metadata exactly channels/parseCount and view unchanged. No field enters the76-byte image record. Reject an unusable retained device extent with a source-qualified static waveform-record refusal before ready metadata or drawing.

The page validates and retains these two scalars only under the same current live show/frame/source/generations/intent that owns the ready relay. It maps client coordinates through the actual canvas DOM rectangle into these device dimensions before sending plain readout/caliper points. It never multiplies DPR again. The renderer continues to use its actual owned canvas dimensions for draw and helpers and never trusts device dimensions supplied by page input. No extent fields are added to ecg-view requests or their successful draw ACKs. Source replacement retires the kept scalar extent.

Later reserved resize ACKs already carry deviceWidth/deviceHeight. That separately reviewed component updates the page extent only after its qualified native resize and redraw success. Resize remains unimplemented and AC28 open in this first source slice.

Controls distinguish actual initial CSS400x300 atDPR2 yielding an800x600 native canvas from a stale300x150 placeholder, and require CSS cursor100/75 in a400x300 DOM rectangle to become device200/150. DPR1 uses400x300 and100/75. No source/header/window arithmetic is duplicated and no pixel bytes reach the page.


## Coordinator resize completion amendment, 2026-11-19

Approved after independent corrected pass2, 0 defects, 0 smells and 0 nitpicks, against draft SHA98e34cfd9081b3192d3d34093b1a0ff20c5a14ddb168130d5fe1cd64dfe70cb4. Reviewed product f4afe152b7bf9b50ac8255728d8a849fd24ccd61. Implementation, actual resize and AC28 acceptance remain open. This amendment completes the reserved resize seam with no new bitmap allowance, canvas, scheduler, dependency or tolerance. Its explicit viewport-fault boundary supersedes the earlier absolute all-failure rollback interpretation.

## Observable success and failure

A valid admitted resize redraws the retained recording at the actual new device extent in the same worker task. A qualified acknowledgement follows successful drawing. The visible signal is never left cleared or partially drawn as a successful result. Unchanged device extent and identical accepted view produce no bitmap dimension assignment or redundant signal draw. CSS/DPR bookkeeping may still need updating through the existing native resize function.

Input, native future-extent arithmetic and shared geometry admission run before the native resize call. A refusal at these stages leaves native canvas/session state and visible pixels intact. The accepted source record/view remains available for a valid later request. Points, caliper and stale callback authority have already retired when the new geometry was queued.

A catchable failure inside native resize or subsequent context drawing is a terminal failure of that canvas cohort. Existing native resize can partially mutate Session before returning an error, and context failures can occur after filling the bitmap. Under the fixed storage budget there is no authoritative old waveform bitmap for rollback. This amendment replaces an absolute all-failure rollback interpretation with explicit viewport failure, following HLD23's viewport-error policy and HLD31's named unavailability. It approves no ordinary-refusal exception or false success.

Before retiring the pair, capture its current page owner. For an already displayed owner of this pair, retain that existing page-only owner object with frameFailed set and native/input authority retired, keep vp.remoteDisplayed true, and preserve the committed local state. Keeping this failed page owner also keeps the existing Show local action reachable. Its waveform UI/data references are cleared. Do not introduce a new tombstone type or call remotePairPoisoned's automatic remoteRelease path. For a not-yet-displayed owner, resolve failure and clear the owner without revealing any new remote picture. An owner of another pair is untouched.

The page replaces the failed signal canvas inside its existing opaque remote wrapper with a static, clearly named error card. The wrapper remains above local content. It does not call local showFault, clear paintedImage or reveal a hidden local image. Only Show local restores that committed local state. The failed cohort is retired, including both workers/ports/RAF/pending input. A new remote attempt requires refetch and a fresh pair. Do not label a non-trap canvas failure as a Rust panic or reuse its native state. An initial source failure before remote activation leaves the local image visible as today.

The ordinary pre-mutation accepted-view restoration and valid-later-request contract in this amendment applies to resize only. Existing ecg-view validation/numeric-refusal behavior remains unchanged: the failed record/publication is retired and the current false-status path names the failure. This amendment adds no ordinary ecg-view accepted-view retry schema or rollback promise, including first draw. A failed first ecg-view still leaves the local picture visible.

The new terminal canvas-cohort boundary also applies to an ecg-view context failure after painting begins. It uses canvas-fault and the same explicit viewport error rather than leaving partial signal pixels visible. Structural/numeric no-touch source refusal and terminal provider failure remain separate observations. Fatal engine OOM is not a catchable no-touch result.

### Pure native future extent

Add a private render-build previewCpuCanvasResize(cssWidth,cssHeight,dpr) export returning a pointer to one fixed preallocated 8-byte little-endian record, width:u32 at0 and height:u32 at4. Native errors throw through the existing Result binding. No Session, canvas, settlement or source state changes on this preview. Reuse device_extent exactly, including its existing DPR narrowing, rounding and minimum/saturation behavior.

Factor the existing checked RGBA byte-length arithmetic into one crate-private concrete helper used by Session's buffer preparation and this preview. This rejects impossible products before resize without inventing a new size threshold. Preserve existing arithmetic/refusal semantics for existing callers. The preview adds eight fixed bytes, no per-call native heap owner or full-frame storage, and changes no budget constant.

The fixed slot lives for the module lifetime. Use checked pointer conversion and non-panicking borrow handling. Copy exactly eight bytes through existing bulk memory authority using a fresh current-memory view, then keep only the two JS numbers before another native call or await. Invalid calls must never cause a stale record to be consumed. The export is render-build only and must not enlarge the separate video/decode export contracts. Register the real generated declaration and existing export inventory. A release build and actual target tests must confirm the contract, without a size re-baseline assumption.

### One queued geometry/view candidate

The reserved request becomes exactly:

`{kind:'resize',id,generation,intent,frame:0,width,height,dpr,view}`.

The added view is the existing complete seven-field plain waveform view, with the same validation and channel visibility bounds. The existing pair RAF/batch slot and source/show/intent/choice fences own the whole candidate. Resize supersedes older input/output authority immediately. Same-source configuration input waits while current geometry is pending, rather than issuing old-coordinate points. No new scheduler, numeric age rule or independent counter is added.

At the renderer, require the current native waveform source, captured decode source, render generation, current Show/intent/frame0 and an already successful waveform draw for that Show. Requalify after any await before native access. Obtain future extent through the preview, then call the SAME shared preflightWaveform on the private candidate. Keep the accepted source view unchanged until success. Prepared geometry scratch may change, since every later draw replans.

Invoke resizeCpuCanvas only after admission. Read the actual retained canvas width/height and require agreement with the preview. Preserve its unchanged-extent behavior. A changed bitmap or changed view requires shared drawWaveform returning true. Otherwise retain the existing pixels without calling the shared painter. Commit the accepted view only after success, with no samples or image facts sent to the page. Any unexpected refusal/throw after native resize begins takes the terminal cohort path, never a retry over potentially inconsistent native state.

A successful reply is exactly:

`{kind:'resize',id,ok:true,generation,intent,frame:0,deviceWidth,deviceHeight,drawn}`.

The two device extents are actual positive u32 values. drawn is true when redraw completed, false only for unchanged extent and identical view. No page pixels, buffer, sampled value or fake image header enters this message.

An ordinary pre-mutation refusal is exactly:

`{kind:'resize',id,ok:false,code:'waveform-record',generation,intent,frame:0,deviceWidth,deviceHeight,view}`.

It returns the current actual extent and accepted view using the existing bounded metadata snapshot mechanism. Only the still-current page choice can restore that accepted view/UI. An older refusal cannot roll back newer input. There is no automatic unbounded retry. A later valid resize or explicit refetch can recover, and an acknowledged-geometry mismatch keeps point input unavailable rather than guessing coordinates.

### Physical pair state and terminal faults

A successful resize updates physical pair.boundWidth/boundHeight/boundDpr bookkeeping even if its UI owner was cancelled. Retain its pending finalizer until its real reply, like stage acquisition bookkeeping. Validate the captured pair, request and reply tuple first. UI publication still requires the current owner/choice. Worker messages are handled synchronously in their actual FIFO order, so a newer stage's initial presentation observes the completed native CSS/DPR configuration. Do not discard the only physical outcome when retiring UI callbacks.

A terminal mutation failure uses a new pair-scoped exact plain message:

`{kind:'canvas-fault',code:'waveform-record'}`.

It is accepted only from the bound render Worker event channel of that captured live pair. It retires that entire pair, even when a newer source has been queued on the same physically shared canvas. It cannot affect another pair/current viewport. The render worker quiesces all native calls after declaring this fault. This is distinct from source-refused, whose source-generation qualifiers cannot safely retire a physically failed pair after source cancellation. The error card is shown only for a currently displayed owner of the failed pair. A not-yet-displayed owner fails normally and keeps its local image. Existing Rust-trap poisoning retains its separate behavior.

Visible layout changes queue current cell client width/height and DPR for displayed waveform owners, including inactive visible cells. Hidden/zero-size cells retire input and wait for valid reveal geometry. A first displayed waveform whose reused pair has different physical bounds queues resize after its successful first draw. Update page device extents only after a current successful reply. Never use placeholder300x150, infer actual extent twice or send image packed commands/Settle for a waveform.

### Required discriminating evidence

- Existing Core draw/preflight golds remain unchanged. Future-extent tests cite the shared native rounding provider. Actual built export valid/refused/valid calls prove no session/canvas mutation and fresh eight-byte copy across memory growth.
- Worker valid changed resize draws retained data once, unchanged extent/view does not assign dimensions or redraw, and a changed view still draws at unchanged extent. Invalid shape/derived geometry/byte overflow refuses before native mutation and retains pixels/source.
- Simulated native partial mutation and post-fill context throw produce no success, quiesce native calls, retire the pair and show an opaque named viewport error. Hidden local pixels/readout remain hidden until Show local, which restores exact committed local record/view without another waveform fetch.
- A cancelled source's completed resize still updates its physical pair ledger before a newer stage presents. A cohort fault from the cancelled source retires that same unusable pair, while another pair stays untouched. Stale ordinary errors and old-geometry ACKs cannot overwrite newer geometry/view/readout.
- Real normal-worker browser resize at DPR1/2 returns the three independently derived traces at the new actual extent, preserves accepted view and native parseCount1, makes no extra waveform HTTP/decode transfer, and replays source/view/Show-local boundaries. Readouts/calipers use the new acknowledged extent exactly once.
- Record release/build/functional evidence separately from deferred memory/performance observations. No security/CSP/probe or actual trap acquisition is introduced. No completion, full feature gate or AC28 acceptance is implied by this draft.

## Coordinator window-list clarification

This clarifies the AC20 window-list clause of Scope item 4, the local
route's image controls list, after the painters observer's first
independent review. It changes no tolerance, benchmark requirement or
operator decision.

The image controls clause lists the window list among the controls that
refuse with "Not available on a waveform." A window-list refusal is a click
on a row, and over a displayed local waveform the list has no row to click:
`syncWindowList` offers rows for the current image only, and a waveform is
not one. Before this clarification the product left the list empty with the
image sentence "This image has no window to set." over a waveform, which the
review found. The honest form of the clause is therefore that over a
displayed local waveform the window list offers no row and its note carries
exactly "Not available on a waveform.", the one named sentence, in place of
any image sentence. A guarded branch was added to `syncWindowList` for the
displayed-signal case, and the first waveform draw syncs the list once more
because the selection had synced it before the field turned true. The number
keys, the other preset route, keep refusing with the same sentence on the
status line. Showing an image in the cell rebuilds the list from that image
as before. The browser case asserts the empty list and the note's exact text
over the waveform, and the rebuilt list after the image returns.

## Operator decision on completion, 2026-11-23

The operator completed F-265 in S48 while F-202 and F-245 are carried. The
rows that rest on the remote route are recorded as depending on those two
stories, and they are verified again when F-202 and F-245 land in S49.
On 2026-11-23 the operator further ruled that AC26's measured cornerstone
comparison is carried to S49, owned by F-288, and the
More row keeps saying it is pending.
