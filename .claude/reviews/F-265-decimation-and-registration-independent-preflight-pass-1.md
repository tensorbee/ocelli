# F265 decimation and registration preflight

**3D / 0S / 0N** in the frozen decimation browser. Registration is clean and refusal N1 is closed. This report pins the candidate before subsequent root repairs.

Reviewed full tree `ce8859dfab9d78fd3ebe348a630c7bc048eccba1` over `1dc8501dfefcb70026817337bcdf3e1457858ad1`. Exact three paths: new `waveform-decimation.mjs`, one positive fixture SOP change in `waveform-refusals.mjs`, and bin registration. Decimation Git blob `8aeb953e5776580afdb493adf06478e38b85471f`, SHA256 `da3f03b84c60312066575b46dfb988977852a6e7184d534236aa2be6fecf4ba9`. Source-only review, no execution or edits. Coordinator's later actual request2-vs1 failure is attributed evidence consistent with D1, not my execution.

## D1. Redundant startup selection invalidates exact one-request expectation

The one-series folder auto-selects the spike. The explicit click on the same series then retires/reloads it. If startup has already issued its waveform request, final requests.length1 rejects correct behavior with two requests. Remove the redundant explicit click and wait for the actual automatically committed owner. Preserve the exact no-refetch count across resize. This is the same setup defect identified independently in the readout draft.

## D2. Last stroke is not the full redraw's path inventory

The observer stores every white stroke but the assertion selects only `.at(-1)` at width100. It cannot establish the total <=200 command limit across that draw. An overdrawn earlier stroke can be ignored. Conversely, permitted batching across multiple trace strokes can fail because the final stroke alone need not contain column3. The approved renderer has no one-stroke-per-lane contract.

Capture all white path commands of one actual qualified redraw, using its existing draw boundary, and assert the flattened ordered raw move/line stream. Do not sum previous redraws. Count all commands, preserve original order and spike pixels, and allow valid stroke batching. A real-context forwarding wrapper remains appropriate.

## D3. The claimed sample30/35 ownership lacks exact x assertions

The fixture correctly has first column3 maximum+1 at index30 and minimum-9 at35. The test filters only floor(x)==3 and checks y values. A wrong maximum at sample32 or34 and a wrong minimum x3.9 can pass those assertions while violating the claimed original indices. Require the exact independently derived x3 and x3.5 in the ordered column3 pair, alongside the existing y and physical spike witnesses. These are exact finite coordinates for the specified timeSpan1/width100 fixture, not a tolerance change.

## Correct arithmetic and retained scope

1000 samples at1000Hz give duration1s and width100 gives10 samples per column. The alternating range[-9,1] is10 raw units, gain h/12.5, zero baseline.28h. Sample30+1 is y.2h at x3. Sample35-9 is yh at x3.5. The bottom white pixel at column3/4 and off-spike absence at70 are valid physical discriminators. SS16 word framing is even and calibration is deliberately absent, so these are raw values. The actual context calls are forwarded, not replaced by mock geometry.

The positive refusal recovery now explicitly uses General ECG .9.1.1 while malformed fixtures retain .9.1.2. This closes the prior naming/admission nit without changing any numerical gold. The bin gate description names the three browsers and executes each with the same matched F265 viewer binary in the existing && chain. Existing browser invocations and DPR1/2 remote cases are preserved. No gate weakening, build-input change or new runtime policy appears in those two repair pieces.

No browser/AC18/full F265 acceptance is granted until repaired controls run. The previously successful command/spike assertions are useful evidence, but do not by themselves resolve the missed full-draw and exact-index discriminators above.
