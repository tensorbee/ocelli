# F-265 readout and caliper independent source review, pass1

Immutable full tree `2f242dbaf7d1acca9e09acd0dca1733de09e58a1` over `057da5035cabc983a61311ecda8adc7c4dc616c6` in `/private/tmp/ocelli-s48-f265-glm`. Read complete added source/test delta, author handoff, canonical Scope3 and final interface clarification, and independent control draft. No tests, probes, builds, browser, measurements, security checks or subagents executed by this reviewer.

**1 defect, 0 smaller issues, 0 nitpicks.** Numeric and lane-ownership implementation appears sound within this slice, but the implemented readout call shape differs from the approved API. No whole-feature or rendering acceptance.

## D1. readWaveformPoint changes the approved numeric x/y interface

Canonical Scope3 declares `readWaveformPoint(samples,header,view,x,y,deviceWidth,deviceHeight)`. The final coordinator clarification adds its unit result and makes CALIPER points readonly objects. It does not replace the readout's separate numeric coordinates. Root has explicitly confirmed the numeric readout API remains authoritative.

Candidate waveform.ts readWaveformPoint instead takes one WaveformPoint object followed by width/height, and all new permanent callers use that replacement shape. A valid approved call `readWaveformPoint(s,h,v,368,225,600,300)` therefore supplies point368. point.x/point.y are undefined, so the finite check returnsnull before any correct sample lookup. Type consumers of the approved seven-argument signature also fail. This is an actual consumer/API incompatibility, not a numeric rounding defect or stale gold.

Restore separate numeric x/y parameters and adapt the author tests to that contract. Keep the object points for caliper only. No overload, compatibility wrapper, expected-value adjustment or canonical API redesign is needed. The prepared independent controls intentionally use the approved numeric signature and should remain unchanged. Do not present their potential null results at this candidate as thirteen numeric semantic REDs.

## Numeric and ownership assessment

Visible channels are counted only for exacttrue flags, compacted in original header order and mapped through half-open device-height lanes. Returned identity is the original channel index. y outside[0,height), invalid dimensions, no visible channel and nonfinite coordinates returnnull. The caliper selects its owner once from p0.y. Both x indices and channel-major samples use that owner even when p1.y crosses a differing unit or leaves the canvas. p1.y must remain finite but does not select another channel.

The relative index expression cancels view start against channel offset before adding normalized x time and multiplies by fs, rounds then clamps the sample index. Finite x is not clamped to the canvas. At common2^53 offset the selected sample can therefore be1 even though its absolute representable timestamp rounds to the offset. Caliper index difference preserves positive elapsed time. Values use the one existing channel-major vector directly, with no recalibration, grouping conversion, windowing, pointer-height interpolation or sample-buffer copies. Either selected padding NaN returnsnull. The unit is the channel's own code, empty for empty-unit or status containing UNCALIBRATED.

AC19 x368 yields t0.5244, scaled249.7 and sample250, whose own time is0.525 and value0.5. Sample249's-1.5 distinguishes floor. The independent half-pixel control additionally distinguishes an unwanted+0.5 shift. AC17 x0 versus500 over501 samples/fs500 span1.002 gives exactly sample0/sample500, delta1s and2mV. Reversed x preserves those absolute deltas, with decoy other-channel values refusing a cross-channel interpretation.

The author's corrected unit fixture is independently correct: four samples/fs500 yield span0.008, x100/width400 maps to index1. The channel-major body `[0,7,0,0,0,9,0,0]` therefore yields7 and9 in the two original channels. This is a legitimate fixture-index correction, not a tolerated wrong expected result. No numerical defect is established by that edit.

Parser, default/grid helpers and existing tests are preserved by this append-only two-file delta. Author62 permanent units/lint/types are receipts, not independent API approval. Earlier missing-export failures are setup/API absence and not arithmetic mutation evidence. Root direct checks were running at assignment. Public export/serving, draw, grouped fit, producer/remote/lifecycle and real browser AC17/19 remain open.

Final immutable SHA256 values:

- waveform.ts: `67824eda88448a2eb27d2c6067cef716abc26d0aa8bee178fe877345776cb3a4`.
- waveform.test.ts: `13ba89354b3cc2f6c5bab05c42695b7971e86325d29746da561ca4d8d7744b92`.

Independent controls are separately preflighted at `/private/tmp/F265-readout-controls-independent-review-pass-1.md` and remain unexecuted by this reviewer.
