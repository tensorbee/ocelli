# F265 sample readout browser preflight

**1D / 0S / 0N.** The fixture arithmetic and intended consumer discriminators are sound, but startup request-count setup needs correction.

Frozen full tree `1dc8501dfefcb70026817337bcdf3e1457858ad1` over `be8201bad5bbf1907c0e9276f3447173d380f652`, sole new `examples/folder-viewer/tests/browser/waveform-readouts.mjs`. Git blob `cec47360046c77e80ece03ea19ee1599dbf96903`, SHA256 `7f85536d07afe68a6e5da473784fde337946d1f31e3eb40e09a6b5966734d28a`. Source-only review, no execution or edits. Coordinator reports of actual green/floor-mutant red are attributed, not independently run here.

## D1. Startup auto-selection can make the total request assertion nondeterministic

The page automatically selects its first sorted series after opening a folder. Here that is Exact skew. The browser waits only for seriesList length and then explicitly clicks Exact skew. Actual `loadSeries` retires an existing signal and requests a fresh record even when the series is the same. If the automatic load reaches HTTP before the click, the final `requests.length === 4` rejects a correct page with five legitimate requests. An early click can cancel before that HTTP, explaining a green run without proving deterministic setup.

Settle the initial selected source and avoid reselecting it when it already owns the desired committed record, or explicitly account for the startup load and capture request counts around each selected-record/control phase. Keep the meaningful requirement that pointer reads and geometry changes add no waveform requests. Do not simply permit arbitrary extra requests.

## Independently checked math and scope

- Native sample skew10/500 plus offset .005 is .025s. 415/500 + .025 is .855s. At actual device width600, x368 gives t.5244 and relative index249.7, rounding250. Sample250 is time.525s, calibrated1000*.001*2-1.5=.5mV. Sample249 is -1.5 and offset-ignored index262 is distinct.
- The actual width600 setup uses normal viewport geometry, not substituted samples/header/view. Both calibrated lanes have range[-2.5,.5]mV. Their zero baseline is h/3 and -1.5 plateau at11h/15. x8 precedes the skewed lane start (.025/.855*600 approximately17.54), while x30 lies beyond its first segment. The unskewed positive correctly restores both early traces and sample250 time.5.
- Explicit label, Channel Source Code Meaning and Channel1 fallback paths are represented. UNCALIBRATED keeps raw1000 with empty unit despite calibration fields. Pointer x300 on1.002s/600 yields index251 and time.502s. Actual marked-label text is observed through a forwarding real-context fillText wrapper. This does not itself close adaptive-grid positions, assigned separately to AC29.
- SS12 padding0800 is compared before sign extension. Positive1000 values are representable. The gap spans indices200..300, while x180 and420 address finite segments. Raw group range1000 gives plateau y.2h. Middle x300 produces no sample and no white bridge, while both finite sides must draw. x180 snaps to sample150/time.3s. This separates a blank canvas from a valid broken path.

No global tolerance, native semantics or product policy change is proposed. After deterministic startup accounting, the browser is ready for its bounded run. It does not close all F265 acceptance, fallback/source ordering mutations or the separate grid and transfer instruments.
