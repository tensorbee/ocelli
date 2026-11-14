# F-265 design review, pass 1

**Reviewed**: round 7 draft in `/private/tmp/ocelli-s48-design`, based on
`0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Plan SHA-256: `ebfb973ade238e9ed7c78a655784a0ce6e46487124906062e4f650795902d1cb`.
**Author / reviewer**: GLM authored the draft with Claude's recorded rulings.
Codex reviewed it independently and made no plan or product edits.
**Result**: 1 defect, 0 smells, 0 nitpicks. The five round 7 requests are
present. One additional numeric boundary needs a design rule and acceptance
cases before approval.

## Acceptance challenged

- AC11, AC13 and AC29: the coded-uV channel with UNCALIBRATED status is
  grouped in raw units and loses its displayed unit. Its raw range must not
  change the voltage union, including when channel order changes. Recomputed
  both the intended grid and the code-only grouping error independently.
- AC19: recomputed the pointer mapping, nearest-sample choice and offset.
- AC3, AC8, AC9 and AC22: challenged finite input validation through record
  production and subsequent local or remote display. Finite metadata does
  not establish finite samples or a usable time axis. D1 records this case.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read the complete draft, round 7 brief and self-reviews 19 to 21 | Plan hash above, brief `glm-F-265-s48d7.md` in Claude's preserved scratchpad | Now | 0. D1, S1 and N1 to N3 from the brief are present |
| Read `ECGUtilities.js`, `ECGViewportLegacyAdapter.js` and `CanvasECGRenderPath.js` | Installed cornerstone3D 5.8.2 tree. `ECGUtilities.js` SHA-256 `4e1fd8da002052613eb10ac690441c60e4f794c5b4c684060d0f986a7b7114e9` | Now | 0. Union, fallback, scale, grid doubling and visibility citations agree |
| Read F-202's exports and staged-state rules | F-202 draft SHA-256 `5c72f51af0016b4491d24d145401928bd2dfe23cceb5c9511603a93b8122a47a` | Now | 0. The waveform branch explicitly records its change to the image slot rule |
| Read pydicom calibration | Installed 3.0.2 `waveforms/numpy_handler.py`, lines 205 to 216 | Now | 0. The multiplication and final baseline addition agree |
| Python arithmetic using the plan's expressions | Synthetic constants only, listed below | Now | 0. AC29 values and AC19 mapping agree. Finite calibration and frequency inputs produce the D1 counterexamples |
| Read DICOM PS3.3 C.10.9 and PS3.5 6.2 | Current 2026d pages, linked below | Now | Retrieved. DS permits exponent notation. No f32 representability guarantee follows from the input checks |

Independent arithmetic observations:

```text
150 / (1000 * 1.25) = 0.12, voltage grid 12 and 60 px
150 / (200 * 1.25) = 0.6, pressure grid 60 and 300 px
150 / (6000 * 1.25) = 0.02, raw adaptive grid 8 and 40 px
150 / (600 * 1.25) = 0.2, mV-first voltage grid 20 and 100 px
amplitudeScale 2 gives 24 and 120 px for the 1000 uV union
2000 uV gives skipped minors and 30 px majors
8000 uV gives no horizontal grid
368 * 0.855 / 600 = 0.5244 s
(0.5244 - 0.025) * 500 = 249.7, rounded sample 250 at 0.525 s
```

## Defects

### D1, finite metadata can produce an infinite record sample or duration

**Where**: `F-265-design.md:1051`, `:1079`, `:1189`, AC8 and AC9.

**Trigger and actual design result**: use an otherwise supported SS 16-bit
channel, Bits Stored 16, stored sample 32767, sensitivity DS `1e38`,
correction DS `1`, baseline DS `0`, and a declared unit. All three calibration
inputs are finite, so the stated calibration check admits them. The specified
f64 arithmetic gives `3.2767e42`, which is finite. The specified narrowing to
the WFM1 f32 sample gives positive infinity. The plan has no post-arithmetic
or post-narrowing check and no refusal for this case.

The time axis has the same validation gap: a positive finite Sampling
Frequency DS `1e-320` with two samples passes the frequency condition, while
the specified `samples / fs` duration is infinite. The plan deliberately
does not enforce the General ECG IOD frequency range, so that range cannot
serve as an implicit guard.

**Evidence**: the following independent Python calculations exited 0:

```python
import ctypes
import math

value = 32767 * 1e38 * 1 + 0
assert math.isfinite(value)
assert math.isinf(ctypes.c_float(value).value)
fs = 1e-320
assert math.isfinite(fs) and fs > 0
assert math.isinf(2 / fs)
```

These are calculations of the specified design, not a claim that an existing
waveform implementation was run. The short exponent strings are permitted
DS forms under [PS3.5 6.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_6.2.html).
[PS3.3 C.10.9](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.10.9.html)
defines the calibration inputs and time attributes, but does not guarantee
that derived values fit this project's f32 wire representation. HLD 27.3
requires conversions to be reviewed deliberately. The draft's strictness
rule promises refusal where the reader produces values, rather than a
plausible invalid trace.

**Affected consumers**: the native `/waveform` record and the decode worker's
stage-time record feed the same renderer, readout and caliper. An infinite
sample cannot be treated as a finite physical value. An infinite duration
cannot supply the finite positive scale the time grid and sample lookup
require. Padding NaN is a separately declared sentinel and must remain
distinct from numeric failure.

**Smallest repair and regression**: specify a named refusal when calibration
arithmetic or narrowing produces a non-finite non-padding sample. Specify
finite time offsets and a finite positive derived duration before publishing
the record or accepting its default view. Add the finite-input overflow
fixtures to the acceptance inventory, with ordinary finite positive controls.
Exercise reader refusal through the remote stage as well, asserting that the
body is released, nothing is kept and the next allocation works. Keep the
sample type and limits unchanged unless a separate design decision changes
them. The designer chooses the exact existing refusal-code mapping.

## Smells

None recorded.

## Nitpicks

None recorded.

## Verified clean

Round 7's grouping rule, fixed group units and caller-owned floor/fallback
are applied consistently in the main body, consumer map and AC29. The
UNCALIBRATED uV-coded lane is explicitly raw and labels no physical unit.
The mixed-unit and mV-first grid values agree with independent arithmetic.
The new post-release assertions and reader-refusing stage assertion are in
the approach and test inventory. The blank line requested by N1 is present.
No plan or source edit was made during this review.

## Limitations and handoff

This is a design review. No waveform implementation, native tests, wasm
tests, canvas observation, mutation or profile verification was executed.
Historical self-review notes were read as prior claims, not adopted as
executed acceptance evidence. This pass sampled the cited provider sources
and checked the round 7 changes and numeric composition. It does not certify
every historical source citation in the draft.

Open question 2, whether to add a benchmark subject and runner now or name
the gap and file follow-up work, still belongs to the consolidated operator
round. The draft correctly keeps that question open. GLM should repair D1,
then an independent reviewer should review the changed material. F-202 must
land before implementation of the remote rows. F-273's plan was not opened.
