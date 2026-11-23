# F-265 A3 grid and prepared-label independent source review, pass1

Frozen full tree **77b00c82284c056d7fc6a27a10eda176fc293290** over clean A2ccecc2aec7926142f6a8a7b3650d2b7c1528abfb, worktree `/private/tmp/ocelli-s48-f265-glm`. Canonical final clarification reread SHA256824d3be2c72396a2ae19c7d275ba61f194a4cccb74cb84bd2dd28c1951a0159c. Read the exact two-file source/test delta and saved author results. No execution, tests, probes, product/index edits, native/browser/GPU, performance/security/CSP acquisition or subagents by this reviewer.

**0 defects, 1 smaller issue, 0 nitpicks.** No material A3 rendering-source error found within this bounded recording-command scope. One permanent test reinstates an unapproved exact stroke-batching constraint. AC18 and actual canvas/consumer acceptance remain open.

## S1. Paint-order test requires exactly one stroke of each colour

waveform.test.ts1853 asserts the exact four-element colour sequence minor,major,baseline,trace. The approved contract requires background/grid before traces and labels afterwards, not exactly one stroke per stage. A valid implementation that submits two minor paths or two connected trace segments fails this assertion despite preserving required geometry/order. This repeats the grouping constraint removed from the independently reviewed draw controls.

Replace the exact stroke-count sequence with stage-order assertions permitting repeated strokes within a stage. Keep all grids before the baseline/trace stages and labels after the last trace/stroke, plus exact colour, line-width and label geometry checks. Do not add a source batching rule merely to fit this test. No production fix or gold/tolerance change is indicated by this smaller issue.

## Grid phases and numeric preflight

Time phase uses the fractional second and bounded rational tick numbers0..25/0..5, then relative pixel steps. It never increments an absolute tick index at2^53. Whole seconds are exact multiples of both0.04 and0.2 in the approved decimal time rule. At integer2^53, phase0 therefore gives majors0/60/120/180/240/300 and initial non-major minors12/24/36/48 for300px/1s. The source explicitly corrects a rounded ceil product that would otherwise select a tick behind the represented fraction.

Ordinary pan0.05 at300px/3s yields majors15/35 and skips4px minors. Zoom span1.5 yields majors30/70 and minors6/14/22, with the coincident30 minor suppressed. An independently traced negative pan-0.05 yields a first absolute-zero major near5px then25px under the same per-second phase, rather than view-left anchoring. This is source arithmetic reasoning, not a new executed probe or bit-exact timestamp claim.

Amplitude planning reduces each lane's own zero relative to its compact lane top by bounded remainders. At own zero90 and12/60 pitches, majors30/90/150 and minor78/102 are correct. A narrow lane zero138 gives majors18/78/138 without refitting its hidden widest group. For pressure lane top150/zero240, its60/300 grid has major240 and minors180/300. Raw lane top300/zero390 with8/40 has majors310/350/390/430. These confirm group-specific phase rather than one viewport/global voltage origin. Major/minor suppression derives the fifth-minor class and keeps valid independent major or minor dispositions.

Plans use finite nonnegative relative first positions and safe integer counts derived from extent/pitch, checking final coordinates before paint. Unrepresentable counts refuse before any context operation rather than entering an unsafe/nonadvancing loop. Existing all-hidden behavior remains valid: no division by zero or amplitude grid, only black background and optional viewport time grid. Grid-off bypasses planning/painting without hiding traces/baselines/labels. No arbitrary canvas dimension, amplitude or iteration cap was added.

## Labels, state and allocation

Preparation now allocates reused per-lane/time plans. Draw mutates only their scalar fields and caller-owned grid storage. Painting uses scalar bounded loops, prebuilt labels/widths and existing context methods, with no new application arrays, objects, closures, strings or TextMetrics on successful draw. Existing weak ownership and sample identity/refusal policy remain unchanged.

Label boxes use(5,laneTop,labelWidth+4,18), text uses(5,laneTop+14), explicit14px monospace, yellow, left/alphabetic, matching the researched device-space geometry. The synthetic16-character label under the recording metric7px has width112 and box116. Labels follow all traces, and grid follows the opaque background. Tiny surfaces retain those coordinates and rely on canvas bounds rather than introducing a new inset/font rule. This is a coordinate contract, not an actual clipping/pixel experiment. save/finally restore preserves caller font/alignment/baseline and prior drawing state. A2 validation/path/gain behavior and readout/parser consumers are unchanged.

## Evidence and remaining scope

Author source-stable results report101 permanent units (89 retained plus12 A3), lint, no-emit core types and all15 immutable independent recording diagnostics passing with zero filtered. This is correctly broader than A2's12 selected diagnostics: the three grid controls are now actually included. These are author receipts inspected read-only. Root is running independent functionals separately. The unexecuted-by-reviewer source checks do not establish actual browser pixels, DPR, font rasterization or measured heap behavior.

Only waveform.ts/test.ts differ. Module comments now accurately identify full-resolution grid/label painting as implemented and AC18/consumer routes as deferred. No public index/serving, producer, page/worker, remote route, browser or performance claim is added. Full feature acceptance remains open.

Immutable SHA256 values:

- waveform.ts: `01a610fd0624dfc33793dd8297500683bb8c396efb64fad65e6f00c2e325cbb7`.
- waveform.test.ts: `3bca47033962bd8a365b8cb69556b0862ae1ad466641f99fba5b2badd0993c4b`.
