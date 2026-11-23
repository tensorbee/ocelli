# F-265 A3 grid/label repair independent review, pass2

Frozen full tree **f8599f925c469c81019adc8a1d3d7e632021425e** over previous candidate77b00c82284c056d7fc6a27a10eda176fc293290. Complete A3 component remains relative to accepted A2ccecc2aec7926142f6a8a7b3650d2b7c1528abfb in `/private/tmp/ocelli-s48-f265-glm`.

**0 defects, 0 smaller issues, 0 nitpicks. S1 closes.** Read-only exact delta, immutable component identity and author receipt inspection. No execution, tests, builds, browser, native/GPU, measurements, security work, product/index edits, GLM or subagents by this reviewer.

The only repair-path change is waveform.test.ts. The paint-order assertion now requires all four actual colour stages to exist, permits repeated strokes within stages and refuses any grid stroke after a baseline/trace stage begins. All non-grid stroke colours must remain the declared baseline or trace colour. The last stroke still precedes label text. Thus splitting valid grid or trace paths into multiple strokes no longer fails an invented one-stroke requirement, while omitted stages and grid-over-signal order remain discriminated. No literal geometry, expected colour/width, tolerance or output contract changed.

Production waveform.ts is byte-identical to the reviewed A3 source. Its bounded amplitude/time phase planning, per-group/own-zero mapping, per-second time ticks at2^53, independent helper pitches, labels at5/top+14 with measured-width+4 black18px boxes, prepaint finite/safe-count checks and application-allocation-free draw paths retain the prior source disposition. A2 weak preparation ownership, baseline/trace placement, NaN gaps, samples/readout/parser behavior and caller-state preservation remain unchanged. The full A3 union contains only waveform.ts/test.ts relative to A2.

Author source-stable repair receipt records101 permanent units (89 retained plus12 A3), lint, core no-emit types and all15 unchanged independent diagnostics passing with zero filtered. Those are author results, not this reviewer's execution. Root owns independent functional verification. The receipt clearly distinguishes the actual now-included three grid controls from their earlier A2 exclusion.

This accepts bounded full-resolution grid/label source and the repaired permanent control. It does not establish actual canvas pixels/font rasterization, browser DPR, measured allocation, matched artifacts, routes/public serving or whole F265. AC18 decimation and its ordered-extrema/NaN composition remain a separate implementation component.

Immutable SHA256 values:

- waveform.ts: `01a610fd0624dfc33793dd8297500683bb8c396efb64fad65e6f00c2e325cbb7`.
- waveform.test.ts: `df3f864884703e51c774abedd18688cf9344eebc8ede57f6b0bd0b1e286c9cca`.
